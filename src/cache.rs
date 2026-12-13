use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::config::ensure_state_dir;
use crate::error::Result;
use crate::files::SourceChunk;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Classification {
    Compliant,
    Violation,
    NotApplicable,
    Inconclusive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Probabilities {
    pub compliant: f64,
    pub violation: f64,
    #[serde(rename = "not-applicable")]
    pub not_applicable: f64,
    pub inconclusive: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "status",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Evidence {
    Verified {
        quote: String,
        start_line: usize,
        end_line: usize,
    },
    Ambiguous,
    Unmatched,
    #[default]
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Assessment {
    pub classification: Classification,
    pub probabilities: Probabilities,
    /// Optional concise explanation returned by generative structured-output models.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    #[serde(default)]
    pub evidence: Evidence,
    /// Cached with the decision, then expanded into individual findings for reports.
    #[serde(
        default,
        rename = "additionalEvidence",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub additional_evidence: Vec<Evidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

impl Assessment {
    pub fn requires_review(&self) -> bool {
        matches!(
            self.classification,
            Classification::Violation | Classification::Inconclusive
        )
    }
}

/// Persistent SQLite cache for assessments of a trait at a specific source location.
pub struct EvalCache {
    conn: Mutex<Connection>,
}

impl EvalCache {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            ensure_state_dir(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::initialize(conn)
    }

    pub fn in_memory() -> Result<Self> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS eval_cache (
                 cache_key TEXT PRIMARY KEY,
                 model_id TEXT NOT NULL,
                 assessment_json TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS check_history (
                 id INTEGER PRIMARY KEY,
                 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                 model_id TEXT NOT NULL,
                 summary_json TEXT NOT NULL,
                 files_json TEXT NOT NULL
             );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub(crate) fn record_run(
        &self,
        model_id: &str,
        summary: &impl Serialize,
        files: &[impl Serialize],
        limit: u32,
    ) -> Result<()> {
        let summary = serde_json::to_string(summary)?;
        let files = serde_json::to_string(files)?;
        let mut conn = self.conn.lock().expect("eval cache mutex poisoned");
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO check_history (model_id, summary_json, files_json) VALUES (?1, ?2, ?3)",
            params![model_id, summary, files],
        )?;
        tx.execute(
            "DELETE FROM check_history WHERE id <= (SELECT id FROM check_history ORDER BY id DESC LIMIT 1 OFFSET ?1)",
            [limit],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn history(&self, limit: u32) -> Result<Vec<Value>> {
        let conn = self.conn.lock().expect("eval cache mutex poisoned");
        let mut statement = conn.prepare(
            "SELECT created_at, model_id, summary_json, files_json FROM check_history ORDER BY id DESC LIMIT ?1",
        )?;
        let mut rows = statement.query([limit])?;
        let mut runs = Vec::new();
        while let Some(row) = rows.next()? {
            runs.push(json!({
                "createdAt": row.get::<_, String>(0)?,
                "modelId": row.get::<_, String>(1)?,
                "summary": serde_json::from_str::<Value>(&row.get::<_, String>(2)?)?,
                "files": serde_json::from_str::<Value>(&row.get::<_, String>(3)?)?,
            }));
        }
        Ok(runs)
    }

    pub fn clear_history(&self) -> Result<usize> {
        let conn = self.conn.lock().expect("eval cache mutex poisoned");
        Ok(conn.execute("DELETE FROM check_history", [])?)
    }

    pub fn cache_key(
        model_id: &str,
        file_path: &str,
        chunk: &SourceChunk,
        trait_fingerprint: &str,
        circumstances: Option<&str>,
    ) -> String {
        let mut hasher = Sha256::new();
        // Bump when the evaluation prompt, output schema or cache identity changes.
        hasher.update(b"arbitra-eval-v1\0");
        hasher.update(model_id.as_bytes());
        hasher.update(b"\0");
        hasher.update(file_path.as_bytes());
        hasher.update(b"\0");
        for line in [chunk.start_line, chunk.review_start, chunk.review_end] {
            hasher.update((line as u64).to_le_bytes());
        }
        hasher.update(trait_fingerprint.as_bytes());
        hasher.update(b"\0");
        hasher.update(circumstances.unwrap_or("").as_bytes());
        hasher.update(b"\0");
        hasher.update(chunk.text.as_bytes());
        for binding in &chunk.bindings {
            hasher.update(b"\0");
            hasher.update(binding.as_bytes());
        }
        hex::encode(hasher.finalize())
    }

    pub fn get(&self, key: &str) -> Result<Option<Assessment>> {
        let conn = self.conn.lock().expect("eval cache mutex poisoned");
        let raw: Option<String> = conn
            .query_row(
                "SELECT assessment_json FROM eval_cache WHERE cache_key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        raw.map(|json| serde_json::from_str(&json).map_err(Into::into))
            .transpose()
    }

    pub fn put(&self, key: &str, model_id: &str, assessment: &Assessment) -> Result<()> {
        let json = serde_json::to_string(assessment)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        let conn = self.conn.lock().expect("eval cache mutex poisoned");
        conn.execute(
            "INSERT OR REPLACE INTO eval_cache (cache_key, model_id, assessment_json, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![key, model_id, json, now],
        )?;
        Ok(())
    }

    pub fn clear(&self) -> Result<usize> {
        let conn = self.conn.lock().expect("eval cache mutex poisoned");
        let rows = conn.execute("DELETE FROM eval_cache", [])?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_chunk(line: usize) -> SourceChunk {
        SourceChunk {
            start_line: line,
            review_start: line,
            review_end: line,
            text: "const x = 1;".into(),
            bindings: Vec::new(),
        }
    }

    #[test]
    fn identical_chunks_at_different_locations_have_distinct_keys() {
        let key =
            |path, line| EvalCache::cache_key("m1", path, &sample_chunk(line), "sha256:abc", None);
        let first = key("src/domain/x.ts", 1);
        assert_ne!(first, key("src/infrastructure/x.ts", 1));
        assert_ne!(first, key("src/domain/x.ts", 201));
    }

    #[test]
    fn cache_keys_include_the_review_range_and_context() {
        let mut chunk = sample_chunk(1);
        let key = |c: &SourceChunk| EvalCache::cache_key("m", "f", c, "trait", None);
        chunk.text = "before\naction\nafter".into();
        chunk.review_end = 2;
        let original = key(&chunk);
        chunk.review_start = 2;
        assert_ne!(original, key(&chunk));
        let focused = key(&chunk);
        chunk.text = "changed\naction\nafter".into();
        assert_ne!(focused, key(&chunk));
        let without_binding = key(&chunk);
        chunk.bindings.push("const emit = logger.info;".into());
        assert_ne!(without_binding, key(&chunk));
        let logger = key(&chunk);
        chunk.bindings[0] = "const emit = console.log;".into();
        assert_ne!(logger, key(&chunk));
    }

    #[test]
    fn stores_and_reads_assessments() {
        let cache = EvalCache::in_memory().unwrap();
        let key = EvalCache::cache_key("m1", "src/x.ts", &sample_chunk(1), "sha256:abc", None);
        assert!(cache.get(&key).unwrap().is_none());

        let assessment = Assessment {
            classification: Classification::Violation,
            probabilities: Probabilities {
                compliant: 0.05,
                violation: 0.90,
                not_applicable: 0.03,
                inconclusive: 0.02,
            },
            rationale: Some("Direct tag check instead of guard.".to_string()),
            evidence: Evidence::Unavailable,
            additional_evidence: Vec::new(),
            suggestion: None,
        };

        cache.put(&key, "m1", &assessment).unwrap();
        assert_eq!(cache.get(&key).unwrap(), Some(assessment));
        assert_eq!(cache.clear().unwrap(), 1);
        assert!(cache.get(&key).unwrap().is_none());
    }

    #[test]
    fn cache_key_version_invalidates_stale_legacy_entries() {
        let chunk = sample_chunk(1);
        let current = EvalCache::cache_key("m1", "src/x.ts", &chunk, "sha256:abc", None);
        for legacy_prefix in [
            b"aferir-eval-v6\0".as_slice(),
            b"aferir-eval-v7\0".as_slice(),
        ] {
            let mut legacy = Sha256::new();
            legacy.update(legacy_prefix);
            legacy.update(b"m1\0src/x.ts\0");
            for line in [chunk.start_line, chunk.review_start, chunk.review_end] {
                legacy.update((line as u64).to_le_bytes());
            }
            legacy.update(b"sha256:abc\0\0");
            legacy.update(chunk.text.as_bytes());
            assert_ne!(current, hex::encode(legacy.finalize()));
        }
    }

    #[test]
    fn open_creates_gitignore_only_for_arbitra_state_dir() {
        let dir = tempfile::TempDir::new().unwrap();
        let default_cache = dir.path().join(".arbitra/cache.sqlite");
        let _cache = EvalCache::open(&default_cache).unwrap();
        let gitignore = dir.path().join(".arbitra/.gitignore");
        assert!(gitignore.is_file());
        assert!(std::fs::read_to_string(&gitignore).unwrap().contains('*'));

        // Custom cache directories outside `.arbitra` should not receive a generated .gitignore.
        let custom_cache = dir.path().join("custom-cache/eval.sqlite");
        let _custom = EvalCache::open(&custom_cache).unwrap();
        assert!(!dir.path().join("custom-cache/.gitignore").exists());
    }
}
