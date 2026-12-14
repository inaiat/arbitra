use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

#[cfg(not(unix))]
use crate::config::ensure_state_dir;
use crate::error::{ArbitraError, Result};
use crate::files::file_revision;
use crate::trait_doc::{TraitDoc, parse_trait_markdown, validate_trait_name};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTrait {
    pub trait_doc: TraitDoc,
    pub path: PathBuf,
    pub fingerprint: String,
    pub writable: bool,
}

#[derive(Debug, Clone)]
pub struct StoreSnapshot {
    /// Effective rules in ascending name order.
    pub traits: Vec<StoredTrait>,
    pub version: String,
}

impl StoreSnapshot {
    pub fn by_name(&self, name: &str) -> Option<&StoredTrait> {
        let index = self
            .traits
            .binary_search_by(|stored| stored.trait_doc.name.as_str().cmp(name))
            .ok()?;
        self.traits.get(index)
    }
}

#[derive(Debug, Clone)]
pub enum TraitChange {
    Put(TraitDoc),
    Remove(String),
}

impl TraitChange {
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Put(doc) => &doc.name,
            Self::Remove(name) => name,
        }
    }
}

/// Multi-directory Markdown trait store.
///
/// Later directories override earlier ones by trait name. Writes always go to the
/// primary writable directory (the last entry in `trait_dirs`).
#[derive(Debug, Clone)]
pub struct TraitStore {
    dirs: Vec<PathBuf>,
    lock_path: Option<PathBuf>,
}

impl TraitStore {
    pub fn new(dirs: Vec<PathBuf>) -> Result<Self> {
        Self::build(dirs, None)
    }

    pub fn with_lock_path(dirs: Vec<PathBuf>, lock_path: PathBuf) -> Result<Self> {
        Self::build(dirs, Some(lock_path))
    }

    fn build(dirs: Vec<PathBuf>, lock_path: Option<PathBuf>) -> Result<Self> {
        if dirs.is_empty() {
            return Err(ArbitraError::Config(
                "trait store requires at least one directory".to_string(),
            ));
        }
        Ok(Self { dirs, lock_path })
    }

    pub fn primary_dir(&self) -> &Path {
        self.dirs
            .last()
            .expect("TraitStore always has at least one dir")
    }

    /// Lock file path used on platforms that cannot lock directory handles directly.
    pub fn resolved_lock_path(&self) -> PathBuf {
        self.lock_path
            .clone()
            .unwrap_or_else(|| self.primary_dir().join(".arbitra.lock"))
    }

    pub fn snapshot(&self) -> Result<StoreSnapshot> {
        let mut merged: BTreeMap<String, StoredTrait> = BTreeMap::new();
        let last_idx = self.dirs.len() - 1;

        for (idx, dir) in self.dirs.iter().enumerate() {
            if !dir.exists() {
                continue;
            }
            let mut entries: Vec<PathBuf> = Vec::new();
            for entry in fs::read_dir(dir)? {
                let path = entry?.path();
                if !path.is_file() {
                    continue;
                }
                let is_md = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("md"));
                if is_md {
                    entries.push(path);
                }
            }
            entries.sort();

            for path in entries {
                let raw = fs::read_to_string(&path)?;
                let doc = parse_trait_markdown(&raw, &path)?;
                let fingerprint = file_revision(&raw);
                merged.insert(
                    doc.name.clone(),
                    StoredTrait {
                        trait_doc: doc,
                        path,
                        fingerprint,
                        writable: idx == last_idx,
                    },
                );
            }
        }

        let mut hasher = Sha256::new();
        for (name, stored) in &merged {
            hasher.update(name.as_bytes());
            hasher.update([u8::from(stored.writable)]);
            hasher.update(stored.path.as_os_str().as_encoded_bytes());
            hasher.update(b"\0");
            hasher.update(stored.fingerprint.as_bytes());
            hasher.update(b"\n");
        }
        let version = format!("sha256:{}", hex::encode(hasher.finalize()));

        Ok(StoreSnapshot {
            traits: merged.into_values().collect(),
            version,
        })
    }

    pub fn list(&self) -> Result<Vec<TraitDoc>> {
        Ok(self
            .snapshot()?
            .traits
            .into_iter()
            .map(|s| s.trait_doc)
            .collect())
    }

    pub fn get(&self, name: &str) -> Result<TraitDoc> {
        validate_trait_name(name)?;
        self.snapshot()?
            .by_name(name)
            .map(|s| s.trait_doc.clone())
            .ok_or_else(|| ArbitraError::TraitNotFound(name.to_string()))
    }

    /// Serialize Arbitra writers and check the approved snapshot under the lock.
    /// Individual replacements are atomic. A multi-file write is not a transaction.
    pub fn commit(&self, expected_version: &str, changes: &[TraitChange]) -> Result<()> {
        if self.try_commit(expected_version, changes)?.is_some() {
            return Err(ArbitraError::StoreConflict(
                "stored traits changed while preparing update; retry operation".to_string(),
            ));
        }
        Ok(())
    }

    /// Return the newer snapshot only if the version check failed before any write.
    /// All other failures propagate, including conflicts during a multi-file write.
    pub(crate) fn try_commit(
        &self,
        expected_version: &str,
        changes: &[TraitChange],
    ) -> Result<Option<StoreSnapshot>> {
        let target_dir = self.primary_dir();
        fs::create_dir_all(target_dir)?;
        #[cfg(unix)]
        let lock = fs::File::open(target_dir)?;
        #[cfg(not(unix))]
        let lock = {
            let lock_path = self.resolved_lock_path();
            if let Some(parent) = lock_path.parent() {
                ensure_state_dir(parent)?;
            }
            fs::File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(lock_path)?
        };
        lock.lock()?;

        let current = self.snapshot()?;
        if current.version != expected_version {
            return Ok(Some(current));
        }

        // Validate and stage every replacement before touching any destination.
        let mut names = HashSet::new();
        let mut staged = Vec::with_capacity(changes.len());
        for change in changes {
            let name = change.name();
            validate_trait_name(name)?;
            if !names.insert(name) {
                return Err(ArbitraError::TraitAlreadyExists(name.to_owned()));
            }
            let existing = current.by_name(name).filter(|s| s.writable);
            let path =
                existing.map_or_else(|| target_dir.join(format!("{name}.md")), |s| s.path.clone());
            let replacement = match change {
                TraitChange::Put(doc) => {
                    let mut tmp = NamedTempFile::new_in(target_dir)?;
                    tmp.write_all(doc.to_markdown()?.as_bytes())?;
                    Some(tmp)
                }
                TraitChange::Remove(_) => {
                    if existing.is_none() {
                        return Err(ArbitraError::StoreConflict(format!(
                            "cannot remove missing or shared trait '{name}'"
                        )));
                    }
                    None
                }
            };
            staged.push((path, existing, replacement));
        }

        staged.sort_by_key(|(_, _, replacement)| replacement.is_none());
        for (path, existing, replacement) in staged {
            // Also detect edits made outside Arbitra while the files were being staged.
            if let Some(stored) = existing
                && file_revision(&fs::read_to_string(&path)?) != stored.fingerprint
            {
                return Err(ArbitraError::StoreConflict(format!(
                    "{} changed",
                    path.display()
                )));
            }
            match replacement {
                Some(tmp) if existing.is_none() => {
                    tmp.persist_noclobber(&path).map_err(|err| {
                        if err.error.kind() == std::io::ErrorKind::AlreadyExists {
                            ArbitraError::StoreConflict(format!(
                                "{} already exists",
                                path.display()
                            ))
                        } else {
                            err.error.into()
                        }
                    })?;
                }
                Some(tmp) => {
                    tmp.persist(&path).map_err(|err| err.error)?;
                }
                None => fs::remove_file(path)?,
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn sample_trait(name: &str, req: &str) -> TraitDoc {
        TraitDoc {
            name: name.to_string(),
            subject: "Sample subject.".to_string(),
            requirement: req.to_string(),
            applicability: None,
            purpose: "Sample purpose.".to_string(),
            paths: None,
            tier: None,
            context: None,
        }
    }

    #[test]
    fn competing_writers_cannot_both_commit_one_snapshot() {
        let dir = TempDir::new().unwrap();
        let store = TraitStore::new(vec![dir.path().to_owned()]).unwrap();
        let version = store.snapshot().unwrap().version;
        let barrier = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..8)
                .map(|i| {
                    let job =
                        TraitChange::Put(sample_trait(&format!("rule-{i}"), "First writer wins."));
                    let (store, version, barrier) = (&store, &version, &barrier);
                    scope.spawn(move || {
                        barrier.wait();
                        store.commit(version, &[job])
                    })
                })
                .collect();
            let results: Vec<_> = workers
                .into_iter()
                .map(|worker| worker.join().unwrap())
                .collect();
            assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
            assert_eq!(
                results
                    .iter()
                    .filter(|r| matches!(r, Err(ArbitraError::StoreConflict(_))))
                    .count(),
                7
            );
        });
        assert_eq!(store.list().unwrap().len(), 1);
    }

    #[test]
    fn rejects_raw_file_edits_and_invalid_batches_before_replacing_any_file() {
        let dir = TempDir::new().unwrap();
        let store = TraitStore::new(vec![dir.path().to_owned()]).unwrap();
        let path = dir.path().join("one.md");
        let original = sample_trait("one", "Keep this rule.")
            .to_markdown()
            .unwrap();
        fs::write(&path, &original).unwrap();
        let version = store.snapshot().unwrap().version;
        let change = TraitChange::Put(sample_trait("one", "Replace."));
        assert!(
            store
                .commit(
                    &version,
                    &[change.clone(), TraitChange::Remove("INVALID".into())]
                )
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let edited = original.replace("name:", "# Reviewed by the team\nname:");
        fs::write(&path, &edited).unwrap();
        assert!(matches!(
            store.commit(&version, &[change]),
            Err(ArbitraError::StoreConflict(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    }

    #[test]
    fn multi_dir_layering_and_atomic_commit() {
        let org_dir = TempDir::new().unwrap();
        let repo_dir = TempDir::new().unwrap();

        let base_trait = sample_trait("shared-rule", "Original org rule.");
        fs::write(
            org_dir.path().join("shared-rule.md"),
            base_trait.to_markdown().unwrap(),
        )
        .unwrap();

        let store = TraitStore::new(vec![
            org_dir.path().to_path_buf(),
            repo_dir.path().to_path_buf(),
        ])
        .unwrap();

        let snap1 = store.snapshot().unwrap();
        assert_eq!(snap1.traits.len(), 1);
        assert!(!snap1.traits[0].writable);

        // Override in repo layer and add a new trait.
        let override_trait = sample_trait("shared-rule", "Repo override rule.");
        let new_trait = sample_trait("local-only", "Local rule.");
        store
            .commit(
                &snap1.version,
                &[
                    TraitChange::Put(override_trait.clone()),
                    TraitChange::Put(new_trait),
                ],
            )
            .unwrap();

        // Stale snapshot version must fail.
        let conflict = store.commit(&snap1.version, &[]).unwrap_err();
        assert!(matches!(conflict, ArbitraError::StoreConflict(_)));

        let snap2 = store.snapshot().unwrap();
        assert_eq!(snap2.traits.len(), 2);
        assert_eq!(
            snap2.by_name("shared-rule").unwrap().trait_doc,
            override_trait
        );
        assert!(snap2.by_name("shared-rule").unwrap().writable);
    }

    #[test]
    fn custom_lock_path_keeps_traits_directory_free_of_lock_files() {
        let root = TempDir::new().unwrap();
        let traits_dir = root.path().join(".agents/traits");
        let lock_path = root.path().join(".arbitra/store.lock");
        let store =
            TraitStore::with_lock_path(vec![traits_dir.clone()], lock_path.clone()).unwrap();
        assert_eq!(store.resolved_lock_path(), lock_path);

        let snap = store.snapshot().unwrap();
        store
            .commit(
                &snap.version,
                &[TraitChange::Put(sample_trait(
                    "clean-dir",
                    "Keep traits dir clean.",
                ))],
            )
            .unwrap();

        let names: Vec<String> = fs::read_dir(&traits_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["clean-dir.md".to_string()]);
    }
}
