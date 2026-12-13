use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;
use sha2::{Digest, Sha256};

use crate::error::{ArbitraError, Result};
use crate::trait_doc::TraitDoc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceChunk {
    pub start_line: usize,
    pub review_start: usize,
    pub review_end: usize,
    pub text: String,
    /// Earlier module-level declarations used to interpret names in the review range.
    pub bindings: Vec<String>,
}

impl SourceChunk {
    /// Split the snapshot into leading context, owned lines and trailing context.
    pub(crate) fn parts(&self) -> (&str, &str, &str) {
        let mut breaks = self.text.match_indices('\n');
        let start = if self.review_start == self.start_line {
            0
        } else {
            breaks
                .nth(self.review_start - self.start_line - 1)
                .unwrap()
                .0
                + 1
        };
        let end = breaks
            .nth(self.review_end - self.review_start)
            .map_or(self.text.len(), |(i, _)| i);
        (
            &self.text[..start.saturating_sub(1)],
            &self.text[start..end],
            self.text[end..].strip_prefix('\n').unwrap_or(""),
        )
    }
}

/// Select project files matching `include_patterns`, respecting `.gitignore` and `excludes`.
pub fn select_files(
    project_root: &Path,
    cwd: &Path,
    include_patterns: &[String],
    excludes: &[String],
    exclude_gitignored: bool,
) -> Result<Vec<PathBuf>> {
    if include_patterns.is_empty() {
        return Ok(Vec::new());
    }

    let project_root = canonical_or_owned(project_root);
    let cwd = canonical_or_owned(cwd);
    let project_root = project_root.as_path();
    let cwd = cwd.as_path();

    let exclude_set = build_exclude_set(excludes)?;
    let (direct_files, include_set) = include_filters(project_root, cwd, include_patterns)?;
    let has_globs = !include_set.is_empty();
    let mut matched: HashSet<PathBuf> = HashSet::new();

    let selected = |abs: &Path| {
        let rel = abs.strip_prefix(project_root).unwrap_or(abs);
        (direct_files.contains(abs) || include_set.is_match(rel) || include_set.is_match(abs))
            && !exclude_set.is_match(rel)
            && !exclude_set.is_match(abs)
    };

    for path in &direct_files {
        if (!exclude_gitignored || !path.starts_with(project_root)) && selected(path) {
            matched.insert(path.clone());
        }
    }

    if has_globs || exclude_gitignored {
        // A focused check only needs to visit the parents of its explicit paths.
        let mut ancestors = HashSet::new();
        if !has_globs {
            for path in &direct_files {
                ancestors.extend(path.ancestors().map(Path::to_owned));
            }
        }
        let mut walker = WalkBuilder::new(project_root);
        walker
            .hidden(false)
            .git_ignore(exclude_gitignored)
            .git_global(exclude_gitignored)
            .git_exclude(exclude_gitignored)
            .parents(exclude_gitignored)
            .filter_entry(move |entry| {
                let name = entry.file_name().to_string_lossy();
                name != ".git"
                    && name != ".worktrees"
                    && name != ".arbitra"
                    && (has_globs || ancestors.contains(entry.path()))
            });
        for entry in walker.build() {
            let entry = entry.map_err(std::io::Error::other)?;
            if entry.file_type().is_some_and(|ft| ft.is_file()) && selected(entry.path()) {
                matched.insert(entry.into_path());
            }
        }
    }

    // The walker also hides tracked paths matched by later .gitignore edits.
    // Consult the index for globs or missed direct paths. No index means no tracked files.
    let may_have_missed = has_globs
        || direct_files
            .iter()
            .any(|p| selected(p) && !matched.contains(p));
    if exclude_gitignored
        && may_have_missed
        && project_root.ancestors().any(|dir| {
            let git = dir.join(".git");
            git.is_file()
                || git.join("index").is_file()
                || (git.is_dir() && std::env::var_os("GIT_INDEX_FILE").is_some())
        })
    {
        let paths = tracked_paths(project_root, (!has_globs).then_some(&direct_files))?;
        for raw in paths.split(|&b| b == 0).filter(|s| !s.is_empty()) {
            #[cfg(unix)]
            let name = {
                use std::os::unix::ffi::OsStrExt;
                std::ffi::OsStr::from_bytes(raw)
            };
            #[cfg(not(unix))]
            let name = std::str::from_utf8(raw)
                .map_err(|_| ArbitraError::Config("git returned a non-UTF-8 path".to_string()))?;
            let path = project_root.join(name);
            if matched.contains(&path) || !selected(&path) {
                continue;
            }
            // Deleted entries, submodules and symlinks aren't regular worktree files.
            match path.symlink_metadata() {
                Ok(meta) if meta.is_file() => {
                    if path.canonicalize()?.starts_with(project_root) {
                        matched.insert(path);
                    }
                }
                Ok(_) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
        }
    }

    let mut sorted: Vec<PathBuf> = matched.into_iter().collect();
    sorted.sort();
    Ok(sorted)
}

/// Reject include paths, symlinks, or globs that resolve outside `project_root`.
pub(crate) fn ensure_includes_within_root(
    project_root: &Path,
    cwd: &Path,
    include_patterns: &[String],
) -> Result<()> {
    let root = canonical_or_owned(project_root);
    let cwd = canonical_or_owned(cwd);
    for raw in include_patterns {
        let candidate = if Path::new(raw).is_absolute() {
            PathBuf::from(raw)
        } else {
            cwd.join(raw)
        };
        if let Ok(resolved) = std::fs::canonicalize(&candidate) {
            if !resolved.starts_with(&root) {
                return Err(ArbitraError::Config(format!(
                    "include path '{raw}' resolves outside project root {}",
                    root.display()
                )));
            }
            continue;
        }

        let slash = raw.replace('\\', "/");
        let (prefix, remainder_escapes) = split_non_glob_prefix(Path::new(raw));
        if remainder_escapes || slash.contains("{/") || slash.contains(",/") {
            return Err(ArbitraError::Config(format!(
                "include path '{raw}' resolves outside project root {}",
                root.display()
            )));
        }
        let prefix_candidate = if prefix.is_absolute() {
            prefix
        } else {
            cwd.join(prefix)
        };
        let resolved = resolve_with_existing_ancestor(&prefix_candidate);
        if !resolved.starts_with(&root) {
            return Err(ArbitraError::Config(format!(
                "include path '{raw}' resolves outside project root {}",
                root.display()
            )));
        }
    }
    Ok(())
}

fn split_non_glob_prefix(path: &Path) -> (PathBuf, bool) {
    let mut prefix = PathBuf::new();
    let mut seen_glob = false;
    for comp in path.components() {
        if !seen_glob {
            let has_glob =
                matches!(comp, Component::Normal(seg) if looks_like_glob(&seg.to_string_lossy()));
            if has_glob {
                seen_glob = true;
            } else {
                prefix.push(comp);
                continue;
            }
        }
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return (prefix, true);
            }
            Component::Normal(seg) => {
                let text = seg.to_string_lossy();
                if text.split(['{', '}', ',']).any(|part| part == "..") {
                    return (prefix, true);
                }
            }
            Component::CurDir => {}
        }
    }
    (prefix, false)
}

fn resolve_with_existing_ancestor(path: &Path) -> PathBuf {
    let comps: Vec<Component<'_>> = path.components().collect();
    for split in (1..=comps.len()).rev() {
        let prefix: PathBuf = comps[..split].iter().collect();
        if let Ok(mut resolved) = std::fs::canonicalize(&prefix) {
            for comp in &comps[split..] {
                match comp {
                    Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
                    Component::ParentDir => {
                        resolved.pop();
                    }
                    Component::Normal(seg) => resolved.push(seg),
                }
            }
            return resolved;
        }
    }
    let mut resolved = PathBuf::new();
    for comp in comps {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            other => resolved.push(other),
        }
    }
    resolved
}

fn include_filters(
    project_root: &Path,
    cwd: &Path,
    include_patterns: &[String],
) -> Result<(HashSet<PathBuf>, GlobSet)> {
    let mut direct_files = HashSet::new();
    let mut glob_builder = GlobSetBuilder::new();

    for raw in include_patterns {
        let candidate = if Path::new(raw).is_absolute() {
            PathBuf::from(raw)
        } else {
            cwd.join(raw)
        };

        if !looks_like_glob(raw) && candidate.is_file() {
            direct_files.insert(canonical_or_owned(&candidate));
        } else if !looks_like_glob(raw) && candidate.is_dir() {
            let rel = normalize_glob_pattern(project_root, &candidate);
            let pattern = if rel.is_empty() {
                "**".to_string()
            } else {
                format!("{}/**", rel.trim_end_matches('/'))
            };
            glob_builder.add(Glob::new(&pattern)?);
        } else {
            let rel_pattern = normalize_glob_pattern(project_root, &candidate);
            glob_builder.add(Glob::new(&rel_pattern)?);
        }
    }

    Ok((direct_files, glob_builder.build()?))
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    if !output.status.success() {
        return Err(ArbitraError::Config(format!(
            "git {} failed in {}: {}",
            args[0],
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

/// A base selects the working tree. With no base, pin index blobs at selection time.
pub(crate) fn changed_files(
    root: &Path,
    cwd: &Path,
    include: &[String],
    excludes: &[String],
    exclude_gitignored: bool,
    base: Option<&str>,
) -> Result<BTreeMap<PathBuf, Option<String>>> {
    let root = canonical_or_owned(root);
    let (direct, patterns) = include_filters(&root, &canonical_or_owned(cwd), include)?;
    let exclude_set = build_exclude_set(excludes)?;
    let mut matched = BTreeMap::new();
    let mut add = |raw: &[u8], blob: Option<&str>| -> Result<()> {
        let name = std::str::from_utf8(raw)
            .map_err(|_| ArbitraError::Config("git returned a non-UTF-8 path".into()))?;
        let relative = Path::new(name);
        let path = root.join(relative);
        if exclude_set.is_match(relative)
            || exclude_set.is_match(&path)
            || !(include.is_empty()
                || direct.contains(&path)
                || patterns.is_match(relative)
                || patterns.is_match(&path))
        {
            return Ok(());
        }
        if blob.is_none() {
            match path.symlink_metadata() {
                Ok(meta) if meta.is_file() && path.canonicalize()?.starts_with(&root) => {}
                Ok(_) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e.into()),
            }
        }
        matched.insert(path, blob.map(str::to_owned));
        Ok(())
    };
    let mut args = vec![
        "diff",
        "--raw",
        "--no-abbrev",
        "--relative",
        "-z",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--diff-filter=AMTU",
    ];
    let revision;
    if let Some(base) = base {
        let resolved = git(
            &root,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{base}^{{commit}}"),
            ],
        );
        let mut untracked = vec!["ls-files", "-z", "--others"];
        if exclude_gitignored {
            untracked.push("--exclude-standard");
        }
        // HEAD is absent before the first commit. In that case all index files are new.
        let unborn = base == "HEAD"
            && resolved.is_err()
            && git(&root, &["symbolic-ref", "-q", "HEAD"]).is_ok();
        if unborn {
            untracked.push("--cached");
        }
        untracked.push("--");
        for raw in git(&root, &untracked)?
            .split(|b| *b == 0)
            .filter(|r| !r.is_empty())
        {
            add(raw, None)?;
        }
        if unborn {
            return Ok(matched);
        }
        revision = resolved?;
        args.push(
            std::str::from_utf8(&revision)
                .expect("hex object ID")
                .trim(),
        );
    } else {
        args.push("--cached");
    }
    args.push("--");
    // With rename detection disabled, each raw record has one header and one NUL-delimited path.
    let diff = git(&root, &args)?;
    let mut records = diff.split(|b| *b == 0);
    let invalid = || ArbitraError::Config("invalid git diff --raw output".into());
    while let Some(header) = records.next().filter(|r| !r.is_empty()) {
        let path = records.next().ok_or_else(invalid)?;
        let fields: Vec<_> = std::str::from_utf8(header)
            .map_err(|_| invalid())?
            .split_whitespace()
            .collect();
        let [_, mode, _, oid, status] = fields.as_slice() else {
            return Err(invalid());
        };
        if *status == "U" {
            return Err(ArbitraError::Config(format!(
                "unmerged Git path: {}",
                String::from_utf8_lossy(path)
            )));
        }
        if mode.starts_with("100") {
            add(path, base.is_none().then_some(*oid))?;
        }
    }
    Ok(matched)
}

pub(crate) fn read_snapshot(root: &Path, path: &Path, blob: Option<&str>) -> Result<Vec<u8>> {
    match blob {
        Some(oid) => git(root, &["cat-file", "blob", oid]),
        None => Ok(std::fs::read(path)?),
    }
}

/// Reuse the last full listing in a long-lived MCP process. Always reapply
/// globs, exclusions and filesystem checks to the current working tree.
fn tracked_paths(
    project_root: &Path,
    direct_files: Option<&HashSet<PathBuf>>,
) -> Result<Arc<[u8]>> {
    struct CachedIndex {
        root: PathBuf,
        digest: [u8; 32],
        paths: Arc<[u8]>,
    }
    static LAST_INDEX: Mutex<Option<CachedIndex>> = Mutex::new(None);

    // Let Git resolve linked worktrees, nested projects and custom index locations.
    let index_digest = || -> Option<[u8; 32]> {
        if direct_files.is_some()
            || [
                "GIT_DIR",
                "GIT_WORK_TREE",
                "GIT_INDEX_FILE",
                "GIT_COMMON_DIR",
            ]
            .iter()
            .any(|key| std::env::var_os(key).is_some())
        {
            return None;
        }
        let index = std::fs::read(project_root.join(".git/index")).ok()?;
        Some(Sha256::digest(index).into())
    };
    let before = index_digest();
    if let Some(digest) = before
        && let Some(cached) = LAST_INDEX.lock().expect("index cache poisoned").as_ref()
        && cached.root == project_root
        && cached.digest == digest
    {
        return Ok(Arc::clone(&cached.paths));
    }

    let mut git = Command::new("git");
    git.current_dir(project_root)
        .args(["--literal-pathspecs", "ls-files", "-z", "--cached", "--"]);
    if let Some(direct_files) = direct_files {
        git.args(
            direct_files
                .iter()
                .filter_map(|p| p.strip_prefix(project_root).ok()),
        );
    }
    let output = git.output()?;
    if !output.status.success() {
        return Err(ArbitraError::Config(format!(
            "git ls-files failed in {}: {}",
            project_root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let paths: Arc<[u8]> = output.stdout.into();
    // Do not cache the result if the index changed while Git was reading it.
    if let Some(digest) = before
        && index_digest() == Some(digest)
    {
        *LAST_INDEX.lock().expect("index cache poisoned") = Some(CachedIndex {
            root: project_root.to_owned(),
            digest,
            paths: Arc::clone(&paths),
        });
    }
    Ok(paths)
}

#[derive(Clone, Copy)]
struct CommentSyntax {
    slash: bool,
    block: bool,
    html: bool,
    hash: bool,
    hash_requires_space: bool,
}

impl CommentSyntax {
    const GENERIC: Self = Self {
        slash: true,
        block: true,
        html: true,
        hash: true,
        hash_requires_space: true,
    };

    fn for_path(path: &Path) -> Self {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if matches!(
            file_name,
            "Makefile"
                | "GNUmakefile"
                | "Dockerfile"
                | "Containerfile"
                | "Justfile"
                | "Gemfile"
                | "Rakefile"
                | ".env"
                | ".gitignore"
                | ".dockerignore"
        ) || file_name.starts_with(".env.")
        {
            return Self {
                slash: false,
                block: false,
                html: false,
                hash: true,
                hash_requires_space: false,
            };
        }

        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase);
        match ext.as_deref() {
            Some("css") => Self {
                slash: false,
                block: true,
                html: false,
                hash: false,
                hash_requires_space: false,
            },
            Some(
                "scss" | "sass" | "less" | "pcss" | "styl" | "ts" | "tsx" | "mts" | "cts" | "js"
                | "jsx" | "mjs" | "cjs" | "rs" | "go" | "java" | "kt" | "kts" | "c" | "h" | "cc"
                | "cpp" | "cxx" | "hh" | "hpp" | "hxx" | "cs" | "swift" | "scala" | "dart" | "zig"
                | "jsonc" | "proto" | "groovy" | "gradle" | "sol",
            ) => Self {
                slash: true,
                block: true,
                html: false,
                hash: false,
                hash_requires_space: false,
            },
            Some(
                "html" | "htm" | "xml" | "xhtml" | "svg" | "md" | "markdown" | "mdx" | "vue"
                | "svelte" | "astro",
            ) => Self {
                slash: false,
                block: false,
                html: true,
                hash: false,
                hash_requires_space: false,
            },
            Some("tf" | "hcl") => Self {
                slash: true,
                block: true,
                html: false,
                hash: true,
                hash_requires_space: false,
            },
            Some(
                "py" | "pyi" | "rb" | "sh" | "bash" | "zsh" | "ksh" | "fish" | "pl" | "pm" | "yml"
                | "yaml" | "toml" | "r" | "ex" | "exs" | "cr" | "nim" | "ps1" | "nix" | "mk"
                | "conf" | "cfg" | "ini" | "env",
            ) => Self {
                slash: false,
                block: false,
                html: false,
                hash: true,
                hash_requires_space: false,
            },
            Some("php") => Self {
                slash: true,
                block: true,
                html: false,
                hash: true,
                hash_requires_space: true,
            },
            _ => Self::GENERIC,
        }
    }
}

fn strip_hash_comment(rest: &str, require_space: bool) -> Option<&str> {
    let body = rest.strip_prefix('#')?;
    if !require_space {
        return Some(body);
    }
    let after_hashes = body.trim_start_matches('#');
    if after_hashes.is_empty() || after_hashes.starts_with(char::is_whitespace) {
        Some(after_hashes)
    } else {
        None
    }
}

/// Parse leading file-scoped ignore directives (`arbitra-ignore-file` or `traits-ignore-file`).
///
/// Directives must appear before any non-comment code line and include a non-empty reason:
/// - `// arbitra-ignore-file <name>: <reason>`
/// - `// traits-ignore-file <name>: <reason>`
/// - `/* arbitra-ignore-file <name>: <reason> */`
/// - `# arbitra-ignore-file <name>: <reason>`
/// - `<!-- arbitra-ignore-file <name>: <reason> -->`
pub fn parse_ignore_directives(text: &str) -> HashSet<String> {
    parse_ignore_directives_with(text, CommentSyntax::GENERIC)
}

/// Parse leading file-scoped ignore directives using comment syntax appropriate for `path`.
pub fn parse_ignore_directives_for_path(path: &Path, text: &str) -> HashSet<String> {
    parse_ignore_directives_with(text, CommentSyntax::for_path(path))
}

fn parse_ignore_directives_with(text: &str, syntax: CommentSyntax) -> HashSet<String> {
    #[derive(Clone, Copy)]
    enum Block {
        None,
        SlashStar,
        Html,
    }

    fn extract_directive(raw: &str, ignored: &mut HashSet<String>) {
        let body = raw.trim().trim_start_matches('*').trim();
        let directive = body
            .strip_prefix("arbitra-ignore-file")
            .or_else(|| body.strip_prefix("traits-ignore-file"));

        if let Some(rest) = directive
            && rest.starts_with(char::is_whitespace)
            && let Some((name_part, reason_part)) = rest.trim().split_once(':')
        {
            let name = name_part.trim();
            let reason = reason_part.trim();
            if !name.is_empty() && !name.contains(char::is_whitespace) && !reason.is_empty() {
                ignored.insert(name.to_string());
            }
        }
    }

    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut ignored = HashSet::new();
    let mut block = Block::None;

    for (line_idx, line) in text.lines().enumerate() {
        let mut rest = line.trim();
        let mut at_line_start = true;
        loop {
            match block {
                Block::SlashStar => {
                    if let Some((inside, after)) = rest.split_once("*/") {
                        extract_directive(inside, &mut ignored);
                        block = Block::None;
                        at_line_start = false;
                        rest = after.trim();
                        if rest.is_empty() {
                            break;
                        }
                    } else {
                        extract_directive(rest, &mut ignored);
                        break;
                    }
                }
                Block::Html => {
                    if let Some((inside, after)) = rest.split_once("-->") {
                        extract_directive(inside, &mut ignored);
                        block = Block::None;
                        at_line_start = false;
                        rest = after.trim();
                        if rest.is_empty() {
                            break;
                        }
                    } else {
                        extract_directive(rest, &mut ignored);
                        break;
                    }
                }
                Block::None => {
                    if rest.is_empty() {
                        break;
                    }
                    if line_idx == 0
                        && at_line_start
                        && rest.starts_with("#!")
                        && !rest.starts_with("#![")
                    {
                        break;
                    }
                    if syntax.slash
                        && let Some(body) = rest.strip_prefix("//")
                    {
                        extract_directive(body, &mut ignored);
                        break;
                    }
                    if syntax.block
                        && let Some(after) = rest.strip_prefix("/*")
                    {
                        block = Block::SlashStar;
                        rest = after.trim();
                        continue;
                    }
                    if syntax.html
                        && let Some(after) = rest.strip_prefix("<!--")
                    {
                        block = Block::Html;
                        rest = after.trim();
                        continue;
                    }
                    if syntax.hash
                        && let Some(body) = strip_hash_comment(rest, syntax.hash_requires_space)
                    {
                        extract_directive(body, &mut ignored);
                        break;
                    }
                    return ignored;
                }
            }
        }
    }

    ignored
}

/// Check whether `rel_path` matches a trait's optional `paths` glob filters.
pub fn trait_matches_path(rel_path: &Path, trait_doc: &TraitDoc) -> Result<bool> {
    let Some(patterns) = &trait_doc.paths else {
        return Ok(true);
    };
    if patterns.is_empty() {
        return Ok(true);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(pattern)?);
    }
    let set = builder.build()?;
    Ok(set.is_match(path_to_slash(rel_path)))
}

/// Plain line splitting for callers without a path or context.
pub fn chunk_source(text: &str, chunk_lines: usize) -> Vec<SourceChunk> {
    review_chunks(Path::new(""), text, chunk_lines, 0, usize::MAX)
}

/// Review ranges are disjoint. Model input may also include adjacent source lines.
/// All reported line numbers refer to the original snapshot.
pub(crate) fn review_chunks(
    path: &Path,
    text: &str,
    limit: usize,
    context: usize,
    byte_budget: usize,
) -> Vec<SourceChunk> {
    let limit = limit.max(1);
    let lines: Vec<_> = text.split_terminator('\n').collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let context = context.min(limit).min(lines.len());
    if lines.len() <= limit && text.len().saturating_mul(6) <= byte_budget {
        return vec![SourceChunk {
            start_line: 1,
            review_start: 1,
            review_end: lines.len(),
            text: text.to_owned(),
            bindings: Vec::new(),
        }];
    }
    // Charge the escaped source bytes, including the JSON newline separators.
    let mut offsets = Vec::with_capacity(lines.len() + 1);
    offsets.push(0);
    for line in &lines {
        let cost = if text.len().saturating_mul(6) <= byte_budget {
            line.len() + 2
        } else {
            serde_json::to_string(line)
                .expect("strings serialize")
                .len()
        };
        offsets.push(offsets.last().unwrap() + cost);
    }
    let mut bindings = Vec::new();
    let spans = if lines.len() > limit || offsets[lines.len()] > byte_budget {
        syntax_spans(path, text, &mut bindings)
    } else {
        Vec::new()
    };
    let mut chunks = Vec::new();
    let mut first = 0;
    let mut next_span = 0;
    while first < lines.len() {
        let mut end = first.saturating_add(limit).min(lines.len());
        // Fold a short tail into the last request when it already fits in its context.
        if lines.len() - end <= context {
            end = lines.len();
        }
        // When bytes are the limiting factor, leave room for context on both sides.
        // Preserve a complete remaining window whenever it fits.
        let left = first.saturating_sub(context);
        let right = end.saturating_add(context).min(lines.len());
        let reserve = if context > 0 && offsets[right] - offsets[left] > byte_budget {
            byte_budget / 4
        } else {
            0
        };
        let available = offsets[first].saturating_add(byte_budget - reserve);
        end = first
            + offsets[first..=end]
                .partition_point(|v| *v <= available)
                .saturating_sub(1)
                .max(1);
        while next_span < spans.len() && spans[next_span].0 <= first {
            next_span += 1;
        }
        for &(start, stop) in &spans[next_span..] {
            if start >= end {
                break;
            }
            if stop > end && stop - start <= limit && offsets[stop] - offsets[start] <= byte_budget
            {
                end = start;
                break;
            }
        }

        let (mut left, mut right) = (first, end);
        for _ in 0..context {
            let previous = (left, right);
            if left > 0 && offsets[right] - offsets[left - 1] <= byte_budget {
                left -= 1;
            }
            if right < lines.len() && offsets[right + 1] - offsets[left] <= byte_budget {
                right += 1;
            }
            if (left, right) == previous {
                break;
            }
        }
        let mut chunk = SourceChunk {
            start_line: left + 1,
            review_start: first + 1,
            review_end: end,
            text: lines[left..right].join("\n"),
            bindings: Vec::new(),
        };
        if left > 0 && context > 0 && !bindings.is_empty() {
            let spare = byte_budget.saturating_sub(offsets[right] - offsets[left]);
            chunk.bindings = referenced_bindings(&bindings, &chunk, context, spare);
        }
        chunks.push(chunk);
        first = end;
    }
    chunks
}

struct Binding<'a> {
    text: Cow<'a, str>,
    end_line: usize,
    names: Vec<&'a str>,
    deps: Vec<&'a str>,
}

fn is_go_major_version(segment: &str) -> bool {
    segment
        .strip_prefix('v')
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

fn go_import_spec_names<'a>(spec: tree_sitter::Node<'_>, text: &'a str) -> Vec<&'a str> {
    if let Some(alias) = spec.child_by_field_name("name") {
        return match alias.kind() {
            "package_identifier" => vec![&text[alias.byte_range()]],
            _ => Vec::new(),
        };
    }
    let Some(path_node) = spec.child_by_field_name("path") else {
        return Vec::new();
    };
    let raw = text[path_node.byte_range()].trim_matches(|c| c == '"' || c == '`');
    let segments: Vec<&str> = raw.split('/').filter(|s| !s.is_empty()).collect();
    let Some(&last) = segments.last() else {
        return Vec::new();
    };
    let chosen = if is_go_major_version(last) && segments.len() >= 2 {
        segments[segments.len() - 2]
    } else {
        last
    };
    let base = chosen.strip_prefix("go-").unwrap_or(chosen);
    let base = match base.rsplit_once('.') {
        Some((prefix, suffix)) if is_go_major_version(suffix) && !prefix.is_empty() => prefix,
        _ => base,
    };
    if !base.is_empty() && base.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return vec![base];
    }
    base.split(['.', '-'])
        .filter(|part| {
            !part.is_empty()
                && !is_go_major_version(part)
                && *part != "go"
                && part.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
        .collect()
}

/// Only complete module-level imports and short assignments are candidates.
/// Nested declarations in a different function cannot explain the current scope.
fn collect_module_bindings<'a>(
    node: tree_sitter::Node<'_>,
    text: &'a str,
    out: &mut Vec<Binding<'a>>,
) {
    let node = match node.kind() {
        "expression_statement" | "export_statement" => {
            let Some(child) = node.named_child(0) else {
                return;
            };
            child
        }
        _ => node,
    };
    if node.has_error() {
        return;
    }

    // Go `import_declaration` wraps either a single `import_spec` or a grouped `import_spec_list`.
    if node.kind() == "import_declaration"
        && let Some(first) = node.named_child(0)
    {
        if first.kind() == "import_spec_list" {
            for spec in first.named_children(&mut first.walk()) {
                if spec.kind() != "import_spec" || spec.has_error() {
                    continue;
                }
                let spec_src = &text[spec.byte_range()];
                if spec_src.len() > 1024 {
                    continue;
                }
                let names = go_import_spec_names(spec, text);
                if !names.is_empty() {
                    out.push(Binding {
                        text: Cow::Owned(format!("import {spec_src}")),
                        end_line: spec.end_position().row + 1,
                        names,
                        deps: Vec::new(),
                    });
                }
            }
            return;
        }
        if first.kind() == "import_spec" {
            let source = &text[node.byte_range()];
            if source.len() <= 1024 {
                let names = go_import_spec_names(first, text);
                if !names.is_empty() {
                    out.push(Binding {
                        text: Cow::Borrowed(source),
                        end_line: node.end_position().row + 1,
                        names,
                        deps: Vec::new(),
                    });
                }
            }
            return;
        }
    }

    let source = &text[node.byte_range()];
    if source.len() > 1024 {
        return;
    }
    let is_import = matches!(
        node.kind(),
        "import_statement" | "import_from_statement" | "import_declaration" | "use_declaration"
    );
    let end = if is_import {
        node.end_byte()
    } else if matches!(
        node.kind(),
        "lexical_declaration"
            | "variable_declaration"
            | "assignment"
            | "assignment_expression"
            | "const_item"
            | "var_declaration"
            | "const_declaration"
    ) && !source.contains('\n')
    {
        let Some(eq) = source.find('=') else {
            return;
        };
        node.start_byte() + eq
    } else {
        return;
    };
    let mut names = Vec::new();
    let mut deps = Vec::new();
    let mut pending = vec![node];
    while let Some(child) = pending.pop() {
        if child.start_byte() < end {
            if (child.child_count() == 0 && child.kind().ends_with("identifier"))
                || child.kind() == "shorthand_property_identifier_pattern"
            {
                names.push(&text[child.byte_range()]);
            } else {
                pending.extend(child.named_children(&mut child.walk()));
            }
        } else if !is_import {
            if child.child_count() == 0
                && child.kind().ends_with("identifier")
                && !matches!(child.kind(), "property_identifier" | "field_identifier")
            {
                deps.push(&text[child.byte_range()]);
            } else {
                pending.extend(child.named_children(&mut child.walk()));
            }
        }
    }
    out.push(Binding {
        text: Cow::Borrowed(source),
        end_line: node.end_position().row + 1,
        names,
        deps,
    });
}

fn referenced_bindings(
    bindings: &[Binding<'_>],
    chunk: &SourceChunk,
    mut lines: usize,
    spare: usize,
) -> Vec<String> {
    let words = |c: char| !c.is_alphanumeric() && c != '_' && c != '$';
    let mut names: HashSet<_> = chunk.parts().1.split(words).collect();
    let mut remaining = spare.saturating_sub(16).min(3072);
    let mut selected = Vec::new();
    // Walk backwards so a referenced alias can in turn select its own import.
    for binding in bindings.iter().rev() {
        if binding.end_line >= chunk.review_start
            || !binding.names.iter().any(|name| names.contains(name))
        {
            continue;
        }
        if binding.end_line >= chunk.start_line {
            // An alias in contextBefore already has source text, but may need its import.
            names.extend(binding.deps.iter().copied());
            continue;
        }
        let count = binding.text.lines().count();
        let cost = serde_json::to_string(binding.text.as_ref())
            .expect("strings serialize")
            .len()
            + 1;
        if count > lines || cost > remaining {
            continue;
        }
        lines -= count;
        remaining -= cost;
        names.extend(binding.deps.iter().copied());
        selected.push(binding.text.clone().into_owned());
        if lines == 0 {
            break;
        }
    }
    selected.reverse();
    selected
}

/// Prefer complete declarations and statements when a line boundary would split one.
/// Tree-sitter still exposes intact nodes in partially edited files.
fn syntax_spans<'a>(
    path: &Path,
    text: &'a str,
    bindings: &mut Vec<Binding<'a>>,
) -> Vec<(usize, usize)> {
    let grammar = match path.extension().and_then(|s| s.to_str()) {
        Some("ts" | "mts" | "cts") => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        Some("tsx") => tree_sitter_typescript::LANGUAGE_TSX,
        Some("js" | "jsx" | "mjs" | "cjs") => tree_sitter_javascript::LANGUAGE,
        Some("rs") => tree_sitter_rust::LANGUAGE,
        Some("py" | "pyi") => tree_sitter_python::LANGUAGE,
        Some("go") => tree_sitter_go::LANGUAGE,
        Some("java") => tree_sitter_java::LANGUAGE,
        _ => return Vec::new(),
    };
    let mut parser = tree_sitter::Parser::new();
    if parser.set_language(&grammar.into()).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(text, None) else {
        return Vec::new();
    };
    for node in tree.root_node().named_children(&mut tree.walk()) {
        collect_module_bindings(node, text, bindings);
    }
    let mut spans = Vec::new();
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let start = node.start_position().row;
        let end = node.end_position();
        let stop = end.row + usize::from(end.column > 0);
        if stop > start + 1 && node.is_named() && !node.is_error() {
            let kind = node.kind();
            if kind.ends_with("_declaration")
                || kind.ends_with("_definition")
                || kind.ends_with("_statement")
                || kind.ends_with("_item")
                || matches!(kind, "arrow_function" | "assignment")
            {
                spans.push((start, stop));
            }
        }
        if end.row > start && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return spans;
            }
        }
    }
}

/// Compute `sha256:<hex>` revision digest of a complete file snapshot.
pub fn file_revision(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    format!("sha256:{}", hex::encode(digest))
}

fn build_exclude_set(excludes: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    builder.add(Glob::new("**/.git")?);
    builder.add(Glob::new("**/.git/**")?);
    builder.add(Glob::new("**/.worktrees")?);
    builder.add(Glob::new("**/.worktrees/**")?);
    for pattern in excludes {
        builder.add(Glob::new(pattern)?);
    }
    Ok(builder.build()?)
}

fn looks_like_glob(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[') || s.contains('{')
}

fn normalize_glob_pattern(project_root: &Path, candidate: &Path) -> String {
    let rel = candidate.strip_prefix(project_root).unwrap_or(candidate);
    let slash = path_to_slash(rel);
    slash.trim_start_matches("./").to_string()
}

fn path_to_slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn parses_leading_ignore_directives_and_stops_at_code() {
        let src = r"#!/usr/bin/env node
// arbitra-ignore-file direct-callbacks: Explicit wrapper needed for arity.
// traits-ignore-file legacy-rule: Compatible syntax works too.
// arbitra-ignore-file missing-reason:
const x = 1;
// arbitra-ignore-file after-code: Must be ignored.
";
        let ignored = parse_ignore_directives(src);
        assert!(ignored.contains("direct-callbacks"));
        assert!(ignored.contains("legacy-rule"));
        assert!(!ignored.contains("missing-reason"));
        assert!(!ignored.contains("after-code"));
    }

    #[test]
    fn parses_html_and_hash_ignore_directives() {
        let html = "<!-- arbitra-ignore-file no-inline-script: Theme bootstrap before paint. -->\n<!doctype html>";
        assert!(parse_ignore_directives(html).contains("no-inline-script"));

        let py = "# arbitra-ignore-file typed-returns: Dynamic plugin shim.\ndef f(): pass";
        assert!(parse_ignore_directives(py).contains("typed-returns"));
    }

    #[test]
    fn parses_block_comment_headers_and_inline_block_directives() {
        let with_license = r"/*
 * Copyright 2026 Example Corp.
 * Licensed under MIT.
 */
// arbitra-ignore-file after-banner: Permitted after license header.
/* arbitra-ignore-file css-style: Block directive works too. */
/*
 * arbitra-ignore-file jsdoc-style: Multiline block directive.
 */
export const x = 1;
/* arbitra-ignore-file after-code: Must not apply. */
";
        let ignored = parse_ignore_directives(with_license);
        assert!(ignored.contains("after-banner"));
        assert!(ignored.contains("css-style"));
        assert!(ignored.contains("jsdoc-style"));
        assert!(!ignored.contains("after-code"));

        let inline_code = "/* header */ const x = 1;\n// arbitra-ignore-file after-code: Nope.\n";
        assert!(parse_ignore_directives(inline_code).is_empty());

        let multiline_html =
            "<!--\n  arbitra-ignore-file no-inline-script: Theme init.\n-->\n<div/>";
        assert!(parse_ignore_directives(multiline_html).contains("no-inline-script"));

        // CSS selectors, C preprocessor lines, Rust attributes, and Markdown headings are code, not comments.
        let css_after_selector =
            "#header { color: red; }\n/* arbitra-ignore-file no-inline-color: Bypass. */\n";
        assert!(parse_ignore_directives(css_after_selector).is_empty());
        assert!(
            parse_ignore_directives_for_path(Path::new("styles.css"), css_after_selector)
                .is_empty()
        );
        let css_before_selector =
            "/* arbitra-ignore-file no-inline-color: Legacy theme. */\n#header { color: red; }\n";
        assert!(
            parse_ignore_directives_for_path(Path::new("styles.css"), css_before_selector)
                .contains("no-inline-color")
        );
        assert!(
            parse_ignore_directives_for_path(
                Path::new("styles.css"),
                "# arbitra-ignore-file no-inline-color: Invalid CSS comment.\n"
            )
            .is_empty()
        );

        let c_after_include = "#include <stdio.h>\n// arbitra-ignore-file no-stdio: Bypass.\n";
        assert!(parse_ignore_directives(c_after_include).is_empty());
        assert!(parse_ignore_directives_for_path(Path::new("main.c"), c_after_include).is_empty());

        let rust_attr = "#![allow(dead_code)]\n// arbitra-ignore-file no-dead: Bypass.\n";
        assert!(parse_ignore_directives(rust_attr).is_empty());
        assert!(parse_ignore_directives_for_path(Path::new("lib.rs"), rust_attr).is_empty());

        let md_after_heading = "# Title\n<!-- arbitra-ignore-file doc-rule: Bypass. -->\n";
        assert!(
            parse_ignore_directives_for_path(Path::new("README.md"), md_after_heading).is_empty()
        );
        let md_before_heading = "<!-- arbitra-ignore-file doc-rule: Allowed. -->\n# Title\n";
        assert!(
            parse_ignore_directives_for_path(Path::new("README.md"), md_before_heading)
                .contains("doc-rule")
        );

        let py_coding = "#coding: utf-8\n# arbitra-ignore-file typed-returns: Shim.\ndef f(): pass";
        assert!(
            parse_ignore_directives_for_path(Path::new("shim.py"), py_coding)
                .contains("typed-returns")
        );
    }

    #[test]
    fn chunks_source_with_one_based_start_lines() {
        let src = "l1\nl2\nl3\nl4\nl5";
        let chunks = chunk_source(src, 2);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].start_line, 1);
        assert_eq!(chunks[0].text, "l1\nl2");
        assert_eq!(chunks[1].start_line, 3);
        assert_eq!(chunks[1].text, "l3\nl4");
        assert_eq!(chunks[2].start_line, 5);
        assert_eq!(chunks[2].text, "l5");
    }

    #[test]
    fn preserves_syntax_and_gives_each_line_one_owner() {
        for (file, declaration) in [
            ("x.ts", "export class X {\n  a = 1;\n  b = 2;\n}"),
            ("x.tsx", "function X() {\n  return <b>\n    x</b>;\n}"),
            ("x.js", "const f = () => {\n  run();\n  return 1;\n};"),
            ("x.rs", "fn f() {\n  g();\n  h();\n}"),
            ("x.go", "func f() {\n  g()\n  h()\n}"),
            ("X.java", "class X {\n  int a;\n  int b;\n}"),
            ("x.py", "def f():\n    g()\n    h()\n    return 1"),
        ] {
            let source = format!("\n\n\n{declaration}\n\n\n\n// end");
            let chunks = review_chunks(Path::new(file), &source, 5, 1, 1000);
            assert_eq!(chunks[0].review_end, 3, "{file}");
            assert_eq!(chunks[1].review_start, 4);
            assert!(chunks[1].parts().1.starts_with(declaration));
            assert_eq!(
                chunks
                    .iter()
                    .map(|c| c.parts().1)
                    .collect::<Vec<_>>()
                    .join("\n"),
                source
            );
        }
    }

    #[test]
    fn handles_aliases_at_the_boundary_and_large_statements() {
        let source = format!(
            "{}const emit = console.log\nemit('ready')",
            "// header\n".repeat(199)
        );
        let path = Path::new("example.ts");
        let folded = review_chunks(path, &source, 200, 12, 24000);
        assert_eq!(folded.len(), 1);
        assert_eq!(folded[0].parts(), ("", source.as_str(), ""));
        let source = format!("{source}\n{}", "// tail\n".repeat(60));
        let chunks = review_chunks(path, &source, 200, 12, 24000);
        assert_eq!(chunks.len(), 2);
        assert!(chunks[0].parts().2.starts_with("emit('ready')"));
        assert!(chunks[1].parts().0.ends_with("const emit = console.log"));
        assert_eq!((chunks[1].start_line, chunks[1].review_start), (189, 201));

        let oversized = "function f() {\n  a();\n  b();\n  c();\n  d();\n}";
        let chunks = review_chunks(path, oversized, 3, 1, 1000);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[1].parts(), ("  b();", "  c();\n  d();\n}", ""));
    }

    #[test]
    fn follows_only_referenced_module_bindings_across_long_gaps() {
        let path = Path::new("events.ts");
        let import = "import {\n  send as dispatch,\n} from 'events';";
        let alias = "const emit = dispatch;";
        let src = format!(
            "{import}\n{alias}\nconst unrelated = other;\nfunction f() {{ const emit = noop; }}\n{}emit('ok');",
            "// filler\n".repeat(22)
        );
        let chunks = review_chunks(path, &src, 10, 4, 4096);
        let last = chunks.last().unwrap();
        assert_eq!(last.bindings, [import, alias]);
        assert!(!last.text.contains("dispatch"));
        assert_eq!(chunks[0].bindings, Vec::<String>::new());
        assert!(
            review_chunks(path, &src, 10, 0, 4096)
                .iter()
                .all(|c| c.bindings.is_empty())
        );
        assert_eq!(
            review_chunks(path, &src, 10, 1, 4096)
                .last()
                .unwrap()
                .bindings,
            [alias]
        );
        for chunk in review_chunks(path, &src, 10, 4, 136) {
            let bytes = serde_json::to_vec(&chunk.text).unwrap().len();
            if !chunk.bindings.is_empty() {
                assert!(bytes + serde_json::to_vec(&chunk.bindings).unwrap().len() + 12 <= 136);
            }
        }
    }

    #[test]
    fn resolves_imports_behind_an_alias_already_in_neighboring_lines() {
        let import = "import { send } from 'events';";
        let src = format!(
            "{import}\n{}const emit = send;\nemit('ok');\n// end\n// end",
            "// filler\n".repeat(8)
        );
        let chunks = review_chunks(Path::new("event.js"), &src, 10, 1, 2048);
        assert_eq!(chunks[1].parts().0, "const emit = send;");
        assert_eq!(chunks[1].bindings, [import]);
    }

    #[test]
    fn carries_distant_imports_in_supported_languages() {
        for (file, import, call) in [
            ("x.py", "from events import send as emit", "emit('ok')"),
            ("x.rs", "use events::send as emit;", "fn f() { emit(); }"),
            (
                "x.tsx",
                "import { View as Emit } from 'events';",
                "const x = <Emit />;",
            ),
            (
                "x.js",
                "import * as events from 'events';",
                "events.emit();",
            ),
            ("X.java", "import events.Emit;", "class X { Emit e; }"),
            (
                "x.go",
                "package x\nimport e \"events\"",
                "func f() { e.Emit() }",
            ),
        ] {
            let src = format!("{import}\n{}{}", "\n".repeat(24), call);
            let chunks = review_chunks(Path::new(file), &src, 10, 2, 4096);
            assert_eq!(
                chunks.last().unwrap().bindings,
                [import.lines().last().unwrap()],
                "{file}"
            );
        }
    }

    #[test]
    fn carries_unaliased_and_grouped_go_imports() {
        let single = format!(
            "package x\nimport \"fmt\"\nimport \"example.com/events/v2\"\nimport \"gopkg.in/yaml.v3\"\n{}func f() {{ fmt.Println(events.New(), yaml.Marshal(nil)) }}",
            "\n".repeat(24)
        );
        let chunks = review_chunks(Path::new("single.go"), &single, 10, 4, 4096);
        assert_eq!(
            chunks.last().unwrap().bindings,
            [
                "import \"fmt\"",
                "import \"example.com/events/v2\"",
                "import \"gopkg.in/yaml.v3\"",
            ]
        );

        let grouped = format!(
            "package x\nimport (\n\t\"fmt\"\n\t\"net/http\"\n\te \"example.com/events\"\n\t_ \"net/http/pprof\"\n\t\"os\"\n)\n{}func f() {{ http.ListenAndServe(\":80\", nil); e.Emit() }}",
            "\n".repeat(24)
        );
        let chunks = review_chunks(Path::new("grouped.go"), &grouped, 10, 4, 4096);
        assert_eq!(
            chunks.last().unwrap().bindings,
            ["import \"net/http\"", "import e \"example.com/events\"",]
        );

        // Selecting `net/http` must not transitively pull in `net` and evict actually used imports.
        let sibling_path = format!(
            "package x\nimport (\n\t\"fmt\"\n\t\"net\"\n\t\"net/http\"\n)\n{}func f() {{ fmt.Println(http.StatusOK) }}",
            "\n".repeat(24)
        );
        let chunks = review_chunks(Path::new("server.go"), &sibling_path, 10, 2, 4096);
        assert_eq!(
            chunks.last().unwrap().bindings,
            ["import \"fmt\"", "import \"net/http\""]
        );
    }

    #[test]
    fn leaves_context_when_bytes_force_a_split() {
        let src = "01234567\n".repeat(19);
        let chunks = review_chunks(Path::new("doc.txt"), &src, 200, 2, 80);
        assert_eq!(chunks[1].review_start, 7);
        assert_eq!(chunks[1].parts().0, "01234567");
        assert_eq!(chunks[1].parts().2, "01234567");
        assert_eq!(chunks.last().unwrap().review_end, 19);
    }

    #[test]
    fn respects_escaped_byte_budget_without_dropping_lines() {
        let src = "éé\n\\\\\n\t\n\"\nlast";
        let chunks = review_chunks(Path::new("doc.txt"), src, 200, 12, 10);
        assert!(chunks.len() > 1);
        for chunk in &chunks {
            assert!(serde_json::to_string(&chunk.text).unwrap().len() <= 10);
        }
        assert_eq!(
            chunks
                .iter()
                .map(|c| c.parts().1)
                .collect::<Vec<_>>()
                .join("\n"),
            src
        );
    }

    #[test]
    fn reviews_git_snapshots_with_filters_and_nested_roots() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let src = root.join("src");
        fs::create_dir(&src).unwrap();
        git(&root, &["init", "-q"]).unwrap();
        let file = src.join("app [2].ts");
        let other = src.join("other.ts");
        let deleted = src.join("deleted.ts");
        fs::write(&file, "initial").unwrap();
        fs::write(&other, "stable").unwrap();
        fs::write(&deleted, "delete").unwrap();
        fs::write(root.join(".gitignore"), "ignored.ts\n").unwrap();
        git(&root, &["add", "."]).unwrap();
        let changed = |base| changed_files(&src, &src, &[], &[], true, base).unwrap();
        assert_eq!(changed(None).len(), 3);
        assert_eq!(changed(Some("HEAD")).len(), 3);
        git(
            &root,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "initial",
            ],
        )
        .unwrap();
        assert!(changed(None).is_empty());
        assert!(changed(Some("HEAD")).is_empty());

        fs::write(&file, "staged").unwrap();
        fs::remove_file(&deleted).unwrap();
        fs::write(root.join("outside.ts"), "outside").unwrap();
        git(&root, &["add", "."]).unwrap();
        fs::write(&file, "unstaged").unwrap();
        let new = src.join("untracked.ts");
        fs::write(&new, "new").unwrap();
        fs::write(src.join("ignored.ts"), "ignored").unwrap();
        let staged = changed(None);
        assert_eq!(staged.len(), 1);
        assert_eq!(
            read_snapshot(&src, &file, staged[&file].as_deref()).unwrap(),
            b"staged"
        );
        let working = changed(Some("HEAD"));
        assert_eq!(working.len(), 2);
        assert!(working.contains_key(&new));
        assert_eq!(
            read_snapshot(&src, &file, working[&file].as_deref()).unwrap(),
            b"unstaged"
        );
        let selected = changed_files(
            &root,
            &src,
            &["*.ts".into()],
            &["**/untracked.ts".into()],
            true,
            Some("HEAD"),
        )
        .unwrap();
        assert_eq!(selected.keys().collect::<Vec<_>>(), vec![&file]);
        assert_eq!(
            changed_files(&src, &src, &[], &[], false, Some("HEAD"))
                .unwrap()
                .len(),
            3
        );
        assert!(changed_files(&root, &src, &[], &[], true, Some("--output=oops")).is_err());
        assert!(!root.join("oops").exists());
        fs::remove_file(&file).unwrap();
        assert_eq!(changed(None), staged);
        assert_eq!(changed(Some("HEAD")).len(), 1);
        git(&root, &["add", "-u"]).unwrap();
        assert_eq!(
            read_snapshot(&src, &file, staged[&file].as_deref()).unwrap(),
            b"staged"
        );
    }

    #[test]
    fn selects_files_respecting_gitignore_and_excludes() {
        let dir = TempDir::new().unwrap();
        let git = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .current_dir(dir.path())
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-q"]);
        fs::write(dir.path().join(".gitignore"), "ignored.ts\n").unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::create_dir_all(dir.path().join("dist")).unwrap();
        fs::write(dir.path().join("src/app.ts"), "export const a = 1;").unwrap();
        fs::write(dir.path().join("ignored.ts"), "export const b = 2;").unwrap();
        fs::write(dir.path().join("dist/out.ts"), "export const c = 3;").unwrap();

        fs::write(dir.path().join("src/tracked file.ts"), "tracked").unwrap();
        fs::write(dir.path().join("src/deleted.ts"), "deleted").unwrap();
        git(&[
            "add",
            "-f",
            "--",
            "src/tracked file.ts",
            "src/deleted.ts",
            "dist/out.ts",
        ]);
        fs::remove_file(dir.path().join("src/deleted.ts")).unwrap();
        fs::write(
            dir.path().join(".gitignore"),
            "ignored.ts\nsrc/tracked file.ts\ndist/\n",
        )
        .unwrap();

        let files = select_files(
            dir.path(),
            dir.path(),
            &["**/*.ts".to_string()],
            &["**/dist/**".to_string()],
            true,
        )
        .unwrap();

        assert_eq!(files.len(), 2);
        assert!(files[0].ends_with("src/app.ts"));
        assert!(files[1].ends_with("src/tracked file.ts"));

        // Reuse the listing, but always apply the current filters and ignore rules.
        let glob = |excludes: &[String]| {
            select_files(dir.path(), dir.path(), &["src/*.ts".into()], excludes, true).unwrap()
        };
        assert_eq!(glob(&["src/tracked*".into()]), files[..1]);
        assert_eq!(glob(&[]), files);
        fs::write(
            dir.path().join(".gitignore"),
            "ignored.ts\nsrc/*.ts\ndist/\n",
        )
        .unwrap();
        assert_eq!(glob(&[]), files[1..]);
        git(&["add", "-f", "--", "src/app.ts"]);
        assert_eq!(glob(&[]), files);
        git(&["rm", "-q", "--cached", "--", "src/app.ts"]);
        assert_eq!(glob(&[]), files[1..]);
        fs::write(
            dir.path().join(".gitignore"),
            "ignored.ts\nsrc/tracked file.ts\ndist/\n",
        )
        .unwrap();

        let direct = select_files(
            dir.path(),
            dir.path(),
            &[
                "src/tracked file.ts".into(),
                "ignored.ts".into(),
                "dist/out.ts".into(),
            ],
            &["**/dist/**".into()],
            true,
        )
        .unwrap();
        assert_eq!(direct, files[1..]);
        let nested = dir.path().join("src");
        assert_eq!(
            select_files(&nested, &nested, &[".".into()], &[], true).unwrap(),
            files
        );
        let ignored =
            select_files(dir.path(), dir.path(), &["ignored.ts".into()], &[], false).unwrap();
        assert_eq!(ignored.len(), 1);

        fs::rename(
            dir.path().join("src/tracked file.ts"),
            dir.path().join("src/renamed.ts"),
        )
        .unwrap();
        let moved = select_files(dir.path(), dir.path(), &["src/*.ts".into()], &[], true).unwrap();
        assert_eq!(moved.len(), 2);
        assert!(moved[1].ends_with("src/renamed.ts"));
    }
}
