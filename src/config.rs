use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{ArbitraError, Result};

pub const CONFIG_FILE_NAME: &str = "arbitra.toml";
pub const STATE_DIR_NAME: &str = ".arbitra";
pub const STATE_GITIGNORE: &str = "# Automatically created by arbitra.\n*\n";
pub const DEFAULT_CONFIG_TEMPLATE: &str = include_str!("../arbitra.example.toml");
pub const ALLOWED_HOSTS_ENV: &str = "ARBITRA_ALLOWED_HOSTS";

/// Create `dir` (and parents) and ensure a `.arbitra` state directory carries a
/// self-ignoring `.gitignore` so local cache/lock files never pollute `git status`.
pub(crate) fn ensure_state_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    if dir.file_name() == Some(OsStr::new(STATE_DIR_NAME)) {
        let gitignore = dir.join(".gitignore");
        if !gitignore.exists() {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&gitignore)
            {
                Ok(mut file) => file.write_all(STATE_GITIGNORE.as_bytes())?,
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err.into()),
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub trait_dirs: Vec<PathBuf>,
    pub excludes: Vec<String>,
    pub exclude_gitignored: bool,
    pub execution: ExecutionConfig,
    pub decision_model: DecisionModelConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_decision_model: Option<FastDecisionModelConfig>,
    pub language_model: LanguageModelConfig,
    pub security: SecurityConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trait_dirs: vec![PathBuf::from(".agents/traits")],
            excludes: vec![
                "**/dist/**".to_string(),
                "**/target/**".to_string(),
                "**/coverage/**".to_string(),
                "**/node_modules/**".to_string(),
                "**/.arbitra/**".to_string(),
            ],
            exclude_gitignored: true,
            execution: ExecutionConfig::default(),
            decision_model: DecisionModelConfig::default(),
            fast_decision_model: None,
            language_model: LanguageModelConfig::default(),
            security: SecurityConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExecutionConfig {
    pub decision_concurrency: usize,
    pub max_traits_per_batch: usize,
    pub max_batch_bytes: usize,
    pub chunk_lines: usize,
    /// Lines per side of a review range and a separate limit for earlier bindings.
    pub context_lines: usize,
    /// Maximum number of completed reviews to retain locally. Zero disables history.
    pub history_limit: u32,
    pub cache_path: PathBuf,
}

impl Default for ExecutionConfig {
    fn default() -> Self {
        Self {
            decision_concurrency: 4,
            max_traits_per_batch: 16,
            max_batch_bytes: 24_000,
            chunk_lines: 200,
            context_lines: 12,
            history_limit: 100,
            cache_path: PathBuf::from(".arbitra/cache.sqlite"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DecisionProvider {
    OpenaiCompatible,
    OpenrouterDecisions,
    Typesafe,
    Codex,
    Agy,
    Claude,
}

impl DecisionProvider {
    pub fn is_http(self) -> bool {
        matches!(
            self,
            Self::OpenaiCompatible | Self::OpenrouterDecisions | Self::Typesafe
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LanguageProvider {
    OpenaiCompatible,
    Codex,
    Agy,
    Claude,
}

impl LanguageProvider {
    pub fn is_http(self) -> bool {
        matches!(self, Self::OpenaiCompatible)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DecisionModelConfig {
    pub provider: DecisionProvider,
    pub base_url: Option<String>,
    /// Model name. Optional for `codex` / `agy` (uses CLI default when omitted).
    pub model: Option<String>,
    pub api_key_env: Option<String>,
    pub strict_json_schema: bool,
    /// Optional binary override for CLI providers (`codex` or `agy`).
    pub command: Option<String>,
    /// Optional reasoning effort for CLI providers (e.g. `low`, `medium`, `high`).
    pub effort: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub timeout_secs: u64,
}

impl Default for DecisionModelConfig {
    fn default() -> Self {
        Self {
            provider: DecisionProvider::Codex,
            base_url: None,
            model: None,
            api_key_env: None,
            strict_json_schema: true,
            command: None,
            effort: None,
            headers: BTreeMap::new(),
            timeout_secs: 120,
        }
    }
}

impl DecisionModelConfig {
    pub fn resolved_base_url(&self) -> &str {
        self.base_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(match self.provider {
                DecisionProvider::OpenrouterDecisions => "https://openrouter.ai/api",
                DecisionProvider::Typesafe => "https://api.typesafe.ai/v1",
                DecisionProvider::OpenaiCompatible
                | DecisionProvider::Codex
                | DecisionProvider::Agy
                | DecisionProvider::Claude => "https://openrouter.ai/api/v1",
            })
    }

    pub fn resolved_http_model(&self) -> &str {
        self.model
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(match self.provider {
                DecisionProvider::OpenrouterDecisions => "~typesafe/jev-latest",
                DecisionProvider::Typesafe => "jev-latest",
                DecisionProvider::OpenaiCompatible
                | DecisionProvider::Codex
                | DecisionProvider::Agy
                | DecisionProvider::Claude => "openai/gpt-4.1-mini",
            })
    }

    pub fn resolved_cli_model(&self) -> Option<&str> {
        self.model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn resolved_api_key_env(&self) -> Option<&str> {
        match &self.api_key_env {
            Some(v) => {
                let t = v.trim();
                (!t.is_empty()).then_some(t)
            }
            None if self.provider == DecisionProvider::Typesafe && self.base_url.is_none() => {
                Some("TYPESAFE_API_KEY")
            }
            None if self.provider.is_http() && self.base_url.is_none() => {
                Some("OPENROUTER_API_KEY")
            }
            None => None,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct RawFastDecisionModelConfig {
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    concurrency: Option<usize>,
    #[serde(default = "default_true")]
    verify_findings: bool,
    #[serde(default)]
    provider: Option<DecisionProvider>,
    #[serde(flatten)]
    model: DecisionModelConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "RawFastDecisionModelConfig")]
pub struct FastDecisionModelConfig {
    /// Enable routing `tier: fast` traits to this model. Set to `false` to disable without removing config.
    pub enabled: bool,
    /// Optional concurrency override for fast model calls (defaults to `execution.decision_concurrency`).
    pub concurrency: Option<usize>,
    /// When `true`, fast-tier `violation` / `inconclusive` hits are confirmed and enriched
    /// (exact line, quote, rationale, suggestion) by `[decision_model]`.
    pub verify_findings: bool,
    #[serde(flatten)]
    pub model: DecisionModelConfig,
}

impl From<RawFastDecisionModelConfig> for FastDecisionModelConfig {
    fn from(raw: RawFastDecisionModelConfig) -> Self {
        let mut model = raw.model;
        model.provider = raw
            .provider
            .unwrap_or(DecisionProvider::OpenrouterDecisions);
        Self {
            enabled: raw.enabled,
            concurrency: raw.concurrency,
            verify_findings: raw.verify_findings,
            model,
        }
    }
}

impl Default for FastDecisionModelConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            concurrency: None,
            verify_findings: true,
            model: DecisionModelConfig {
                provider: DecisionProvider::OpenrouterDecisions,
                ..DecisionModelConfig::default()
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LanguageModelConfig {
    pub provider: LanguageProvider,
    pub base_url: Option<String>,
    /// Model name. Optional for `codex` / `agy` (uses CLI default when omitted).
    pub model: Option<String>,
    pub api_key_env: Option<String>,
    pub strict_json_schema: bool,
    /// Optional binary override for CLI providers (`codex` or `agy`).
    pub command: Option<String>,
    /// Optional reasoning effort for CLI providers (e.g. `low`, `medium`, `high`).
    pub effort: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub timeout_secs: u64,
}

impl Default for LanguageModelConfig {
    fn default() -> Self {
        Self {
            provider: LanguageProvider::Codex,
            base_url: None,
            model: None,
            api_key_env: None,
            strict_json_schema: true,
            command: None,
            effort: None,
            headers: BTreeMap::new(),
            timeout_secs: 120,
        }
    }
}

impl LanguageModelConfig {
    pub fn resolved_base_url(&self) -> &str {
        self.base_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("https://openrouter.ai/api/v1")
    }

    pub fn resolved_http_model(&self) -> &str {
        self.model
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("openai/gpt-4.1-mini")
    }

    pub fn resolved_cli_model(&self) -> Option<&str> {
        self.model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn resolved_api_key_env(&self) -> Option<&str> {
        match &self.api_key_env {
            Some(v) => {
                let t = v.trim();
                (!t.is_empty()).then_some(t)
            }
            None if self.provider.is_http() && self.base_url.is_none() => {
                Some("OPENROUTER_API_KEY")
            }
            None => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    pub allowed_hosts: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub project_root: PathBuf,
    pub config_path: Option<PathBuf>,
    pub config: Config,
    /// Per-project variables parsed from `<project_root>/.env` without mutating process env.
    pub dotenv: BTreeMap<String, String>,
}

impl LoadedConfig {
    /// Discover the project root from `start_dir`, parse `.env` if present, and parse `arbitra.toml`.
    pub fn load(start_dir: &Path, explicit_config: Option<&Path>) -> Result<Self> {
        let (project_root, config_path) = if let Some(path) = explicit_config {
            let abs = if path.is_absolute() {
                path.to_path_buf()
            } else {
                start_dir.join(path)
            };
            if !abs.exists() {
                return Err(ArbitraError::Config(format!(
                    "config file not found: {}",
                    abs.display()
                )));
            }
            let root = abs
                .parent()
                .map_or_else(|| start_dir.to_path_buf(), Path::to_path_buf);
            (root, Some(abs))
        } else {
            let root = find_project_root(start_dir);
            let candidate = root.join(CONFIG_FILE_NAME);
            let found = candidate.exists().then_some(candidate);
            (root, found)
        };

        // Parse .env into project-local storage without mutating the global process environment.
        let dotenv = load_dotenv_map(&project_root.join(".env"))?;

        let config = if let Some(path) = &config_path {
            let raw = fs::read_to_string(path).map_err(|err| {
                ArbitraError::Config(format!("failed to read {}: {err}", path.display()))
            })?;
            toml::from_str::<Config>(&raw).map_err(|err| {
                ArbitraError::Config(format!("invalid TOML in {}: {err}", path.display()))
            })?
        } else {
            // Use the same providers as a freshly initialized project.
            toml::from_str::<Config>(DEFAULT_CONFIG_TEMPLATE).map_err(|err| {
                ArbitraError::Config(format!("invalid built-in configuration: {err}"))
            })?
        };

        validate_config(&config)?;

        let project_root = fs::canonicalize(&project_root).unwrap_or(project_root);

        Ok(Self {
            project_root,
            config_path,
            config,
            dotenv,
        })
    }

    /// Look up an environment variable, preferring process environment over the project `.env`.
    pub fn env_var(&self, name: &str) -> Option<String> {
        self.env_var_with(name, |k| env::var(k).ok())
    }

    fn env_var_with(
        &self,
        name: &str,
        process_env: impl Fn(&str) -> Option<String>,
    ) -> Option<String> {
        process_env(name).or_else(|| self.dotenv.get(name).cloned())
    }

    /// Resolve a configured API key env var from process environment or this project's `.env`.
    pub fn resolve_api_key(&self, api_key_env: Option<&str>) -> Result<Option<String>> {
        resolve_api_key_with(api_key_env, |name| self.env_var(name))
    }

    /// Expand `${VAR_NAME}` placeholders from process environment or this project's `.env`.
    pub fn expand_env_placeholders(&self, input: &str) -> Result<String> {
        expand_env_placeholders_with(input, |name| self.env_var(name))
    }

    pub fn resolved_trait_dirs(&self) -> Vec<PathBuf> {
        self.config
            .trait_dirs
            .iter()
            .map(|dir| resolve_path(&self.project_root, dir))
            .collect()
    }

    pub fn resolved_cache_path(&self) -> PathBuf {
        resolve_path(&self.project_root, &self.config.execution.cache_path)
    }

    pub fn resolved_store_lock_path(&self) -> PathBuf {
        self.project_root.join(STATE_DIR_NAME).join("store.lock")
    }

    /// Validate an HTTP endpoint URL against `ARBITRA_ALLOWED_HOSTS` and `security.allowed_hosts`.
    pub fn validate_endpoint(&self, raw_url: &str) -> Result<Url> {
        self.validate_endpoint_with(raw_url, |name| env::var(name).ok())
    }

    fn validate_endpoint_with(
        &self,
        raw_url: &str,
        process_env: impl Fn(&str) -> Option<String>,
    ) -> Result<Url> {
        let parsed = Url::parse(raw_url).map_err(|err| {
            ArbitraError::Config(format!("invalid endpoint URL '{raw_url}': {err}"))
        })?;
        let host = parsed
            .host_str()
            .ok_or_else(|| ArbitraError::Config(format!("endpoint URL has no host: '{raw_url}'")))?
            .to_ascii_lowercase();

        let env_allowed = parse_allowed_hosts_with(|name| self.env_var_with(name, &process_env));
        if let Some(allowed) = env_allowed
            && !host_matches_any(&host, &allowed)
        {
            return Err(ArbitraError::SecurityBlockedHost { host, allowed });
        }

        if !self.config.security.allowed_hosts.is_empty()
            && !host_matches_any(&host, &self.config.security.allowed_hosts)
        {
            return Err(ArbitraError::SecurityBlockedHost {
                host,
                allowed: self.config.security.allowed_hosts.clone(),
            });
        }

        Ok(parsed)
    }
}

pub fn find_project_root(start_dir: &Path) -> PathBuf {
    let mut current = Some(start_dir);
    let mut git_root = None;

    while let Some(dir) = current {
        if dir.join(CONFIG_FILE_NAME).is_file() {
            return dir.to_path_buf();
        }
        if git_root.is_none() && dir.join(".git").exists() {
            git_root = Some(dir.to_path_buf());
        }
        current = dir.parent();
    }

    git_root.unwrap_or_else(|| start_dir.to_path_buf())
}

pub fn resolve_path(root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

pub fn resolve_api_key(api_key_env: Option<&str>) -> Result<Option<String>> {
    resolve_api_key_with(api_key_env, |name| env::var(name).ok())
}

fn resolve_api_key_with(
    api_key_env: Option<&str>,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<Option<String>> {
    let Some(var_name) = api_key_env else {
        return Ok(None);
    };
    let trimmed = var_name.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let val = lookup(trimmed).ok_or_else(|| {
        ArbitraError::Config(format!(
            "required credential environment variable '{trimmed}' is not set"
        ))
    })?;
    if val.trim().is_empty() {
        return Err(ArbitraError::Config(format!(
            "credential environment variable '{trimmed}' is empty"
        )));
    }
    Ok(Some(val))
}

/// Expand `${VAR_NAME}` placeholders in header values from the current environment.
pub fn expand_env_placeholders(input: &str) -> Result<String> {
    expand_env_placeholders_with(input, |name| env::var(name).ok())
}

fn expand_env_placeholders_with(
    input: &str,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<String> {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("${") {
        output.push_str(&rest[..start]);
        let after_start = &rest[start + 2..];
        let Some(end) = after_start.find('}') else {
            return Err(ArbitraError::Config(format!(
                "unclosed env placeholder in header value: '{input}'"
            )));
        };
        let var_name = &after_start[..end];
        let val = lookup(var_name).ok_or_else(|| {
            ArbitraError::Config(format!(
                "environment variable '{var_name}' referenced in custom header is not set"
            ))
        })?;
        output.push_str(&val);
        rest = &after_start[end + 1..];
    }
    output.push_str(rest);
    Ok(output)
}

fn load_dotenv_map(env_path: &Path) -> Result<BTreeMap<String, String>> {
    let raw = match fs::read_to_string(env_path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(_) if env_path.is_dir() => return Ok(BTreeMap::new()),
        Err(err) => {
            return Err(ArbitraError::Config(format!(
                "failed to read {}: {err}",
                env_path.display()
            )));
        }
    };
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut vars = BTreeMap::new();
    for entry in dotenvy::from_read_iter(std::io::Cursor::new(stripped.as_bytes())) {
        let (key, value) = entry.map_err(|err| {
            ArbitraError::Config(format!("failed to parse {}: {err}", env_path.display()))
        })?;
        vars.entry(key).or_insert(value);
    }
    Ok(vars)
}

fn parse_allowed_hosts_with(lookup: impl Fn(&str) -> Option<String>) -> Option<Vec<String>> {
    let raw = lookup(ALLOWED_HOSTS_ENV)?;
    let hosts: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    (!hosts.is_empty()).then_some(hosts)
}

fn host_matches_any(host: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        let p = pattern.trim().to_ascii_lowercase();
        if let Some(suffix) = p.strip_prefix("*.") {
            host == suffix || host.ends_with(&format!(".{suffix}"))
        } else {
            host == p
        }
    })
}

fn validate_config(config: &Config) -> Result<()> {
    if config.trait_dirs.is_empty() {
        return Err(ArbitraError::Config(
            "trait_dirs must contain at least one directory".to_string(),
        ));
    }
    if config.execution.decision_concurrency == 0 {
        return Err(ArbitraError::Config(
            "execution.decision_concurrency must be >= 1".to_string(),
        ));
    }
    if config.execution.max_traits_per_batch == 0 {
        return Err(ArbitraError::Config(
            "execution.max_traits_per_batch must be >= 1".to_string(),
        ));
    }
    if config.execution.max_batch_bytes < 1024 {
        return Err(ArbitraError::Config(
            "execution.max_batch_bytes must be >= 1024".to_string(),
        ));
    }
    if config.execution.chunk_lines == 0 {
        return Err(ArbitraError::Config(
            "execution.chunk_lines must be >= 1".to_string(),
        ));
    }
    if let Some(fast) = &config.fast_decision_model
        && fast.concurrency == Some(0)
    {
        return Err(ArbitraError::Config(
            "fast_decision_model.concurrency must be >= 1".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn loads_default_config_when_absent() {
        let dir = TempDir::new().unwrap();
        let loaded = LoadedConfig::load(dir.path(), None).unwrap();
        assert_eq!(loaded.project_root, fs::canonicalize(dir.path()).unwrap());
        assert!(loaded.config_path.is_none());
        assert_eq!(loaded.config.execution.chunk_lines, 200);
        assert!(loaded.config.exclude_gitignored);
        assert_eq!(
            loaded.config.decision_model.provider,
            DecisionProvider::Codex
        );
        assert_eq!(
            loaded.config.language_model.provider,
            LanguageProvider::Codex
        );
        fs::write(dir.path().join(CONFIG_FILE_NAME), DEFAULT_CONFIG_TEMPLATE).unwrap();
        assert_eq!(
            loaded.config,
            LoadedConfig::load(dir.path(), None).unwrap().config
        );
    }

    #[test]
    fn loads_cli_providers_without_model_or_api_key() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE_NAME),
            r#"
[decision_model]
provider = "agy"
effort = "low"

[language_model]
provider = "codex"
"#,
        )
        .unwrap();

        let loaded = LoadedConfig::load(dir.path(), None).unwrap();
        assert_eq!(loaded.config.decision_model.provider, DecisionProvider::Agy);
        assert_eq!(loaded.config.decision_model.resolved_cli_model(), None);
        assert_eq!(
            loaded.config.language_model.provider,
            LanguageProvider::Codex
        );
        assert_eq!(loaded.config.language_model.resolved_cli_model(), None);
        assert_eq!(loaded.config.decision_model.effort.as_deref(), Some("low"));
    }

    #[test]
    fn loads_explicit_toml_and_validates_allowed_hosts() {
        let dir = TempDir::new().unwrap();
        let cfg_path = dir.path().join(CONFIG_FILE_NAME);
        fs::write(
            &cfg_path,
            r#"
trait_dirs = [".agents/org-traits", ".agents/traits"]

[security]
allowed_hosts = ["llm.internal.example", "*.corp.local"]
"#,
        )
        .unwrap();

        let loaded = LoadedConfig::load(dir.path(), None).unwrap();
        assert_eq!(loaded.resolved_trait_dirs().len(), 2);
        assert!(
            loaded
                .validate_endpoint_with("https://llm.internal.example/v1", |_| None)
                .is_ok()
        );
        assert!(
            loaded
                .validate_endpoint_with("https://ai.corp.local/v1", |_| None)
                .is_ok()
        );
        assert!(matches!(
            loaded.validate_endpoint_with("https://openrouter.ai/api/v1", |_| None),
            Err(ArbitraError::SecurityBlockedHost { .. })
        ));
    }

    #[test]
    fn loads_typesafe_jev_defaults() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE_NAME),
            "[decision_model]\nprovider = \"typesafe\"\n\n[language_model]\nprovider = \"codex\"\n",
        )
        .unwrap();

        let loaded = LoadedConfig::load(dir.path(), None).unwrap();
        let dm = &loaded.config.decision_model;
        assert_eq!(dm.provider, DecisionProvider::Typesafe);
        assert_eq!(dm.resolved_base_url(), "https://api.typesafe.ai/v1");
        assert_eq!(dm.resolved_http_model(), "jev-latest");
        assert_eq!(dm.resolved_api_key_env(), Some("TYPESAFE_API_KEY"));
    }

    #[test]
    fn rejects_zero_chunk_lines() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE_NAME),
            "[execution]\nchunk_lines = 0\n",
        )
        .unwrap();
        let err = LoadedConfig::load(dir.path(), None).unwrap_err();
        assert!(matches!(err, ArbitraError::Config(_)));
    }

    #[test]
    fn partial_config_keeps_codex_defaults_matching_template() {
        let dir = TempDir::new().unwrap();
        let template_cfg: Config = toml::from_str(DEFAULT_CONFIG_TEMPLATE).unwrap();
        assert_eq!(Config::default(), template_cfg);

        fs::write(
            dir.path().join(CONFIG_FILE_NAME),
            "excludes = [\"**/vendor/**\"]\n",
        )
        .unwrap();
        let loaded = LoadedConfig::load(dir.path(), None).unwrap();
        assert_eq!(
            loaded.config.decision_model.provider,
            DecisionProvider::Codex
        );
        assert_eq!(
            loaded.config.language_model.provider,
            LanguageProvider::Codex
        );
        assert_eq!(loaded.config.excludes, vec!["**/vendor/**"]);
    }

    #[test]
    fn dotenv_is_isolated_per_project_without_mutating_process_env() {
        let repo_a = TempDir::new().unwrap();
        let repo_b = TempDir::new().unwrap();
        let key_var = "ARBITRA_TEST_ISOLATION_TOKEN_98765";

        fs::write(
            repo_a.path().join(".env"),
            format!("{key_var}=token-a\nARBITRA_ALLOWED_HOSTS=a.internal.test\n"),
        )
        .unwrap();
        fs::write(
            repo_b.path().join(".env"),
            format!("{key_var}=token-b\nARBITRA_ALLOWED_HOSTS=b.internal.test\n"),
        )
        .unwrap();

        let loaded_a = LoadedConfig::load(repo_a.path(), None).unwrap();
        let loaded_b = LoadedConfig::load(repo_b.path(), None).unwrap();

        assert!(env::var(key_var).is_err());
        assert_eq!(
            loaded_a.resolve_api_key(Some(key_var)).unwrap().as_deref(),
            Some("token-a")
        );
        assert_eq!(
            loaded_b.resolve_api_key(Some(key_var)).unwrap().as_deref(),
            Some("token-b")
        );
        assert_eq!(
            loaded_a
                .expand_env_placeholders(&format!("Bearer ${{{key_var}}}"))
                .unwrap(),
            "Bearer token-a"
        );
        assert!(
            loaded_a
                .validate_endpoint_with("https://a.internal.test/v1", |_| None)
                .is_ok()
        );
        assert!(matches!(
            loaded_a.validate_endpoint_with("https://b.internal.test/v1", |_| None),
            Err(ArbitraError::SecurityBlockedHost { .. })
        ));
        assert!(
            loaded_b
                .validate_endpoint_with("https://b.internal.test/v1", |_| None)
                .is_ok()
        );
        assert!(matches!(
            loaded_b.validate_endpoint_with("https://a.internal.test/v1", |_| None),
            Err(ArbitraError::SecurityBlockedHost { .. })
        ));
        // Process environment takes precedence over project .env when exported.
        let exported =
            |name: &str| (name == ALLOWED_HOSTS_ENV).then(|| "corp.override".to_string());
        assert!(
            loaded_a
                .validate_endpoint_with("https://corp.override/v1", exported)
                .is_ok()
        );
        assert!(matches!(
            loaded_a.validate_endpoint_with("https://a.internal.test/v1", exported),
            Err(ArbitraError::SecurityBlockedHost { .. })
        ));
    }

    #[test]
    fn dotenv_handles_utf8_bom_and_surfaces_parse_errors() {
        let bom_dir = TempDir::new().unwrap();
        fs::write(
            bom_dir.path().join(".env"),
            "\u{feff}ARBITRA_ALLOWED_HOSTS=bom.internal.test\nOTHER_KEY=ok\n",
        )
        .unwrap();
        let loaded = LoadedConfig::load(bom_dir.path(), None).unwrap();
        assert_eq!(
            loaded.dotenv.get(ALLOWED_HOSTS_ENV).map(String::as_str),
            Some("bom.internal.test")
        );
        assert_eq!(
            loaded.dotenv.get("OTHER_KEY").map(String::as_str),
            Some("ok")
        );
        assert!(
            loaded
                .validate_endpoint_with("https://bom.internal.test/v1", |_| None)
                .is_ok()
        );
        assert!(matches!(
            loaded.validate_endpoint_with("https://blocked.example/v1", |_| None),
            Err(ArbitraError::SecurityBlockedHost { .. })
        ));

        let invalid_dir = TempDir::new().unwrap();
        fs::write(
            invalid_dir.path().join(".env"),
            "ARBITRA_ALLOWED_HOSTS=\"unterminated\n",
        )
        .unwrap();
        let err = LoadedConfig::load(invalid_dir.path(), None).unwrap_err();
        assert!(matches!(err, ArbitraError::Config(msg) if msg.contains("failed to parse")));
    }

    #[test]
    fn loads_fast_decision_model_defaults_and_rejects_zero_concurrency() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join(CONFIG_FILE_NAME),
            "[fast_decision_model]\nconcurrency = 16\n",
        )
        .unwrap();
        let loaded = LoadedConfig::load(dir.path(), None).unwrap();
        let fast = loaded.config.fast_decision_model.as_ref().unwrap();
        assert!(fast.enabled);
        assert!(fast.verify_findings);
        assert_eq!(fast.concurrency, Some(16));
        assert_eq!(fast.model.provider, DecisionProvider::OpenrouterDecisions);
        assert_eq!(fast.model.resolved_http_model(), "~typesafe/jev-latest");
        assert_eq!(
            fast.model.resolved_api_key_env(),
            Some("OPENROUTER_API_KEY")
        );

        fs::write(
            dir.path().join(CONFIG_FILE_NAME),
            r#"
[fast_decision_model]
enabled = false
verify_findings = false
provider = "typesafe"
"#,
        )
        .unwrap();
        let disabled = LoadedConfig::load(dir.path(), None).unwrap();
        let fast_disabled = disabled.config.fast_decision_model.as_ref().unwrap();
        assert!(!fast_disabled.enabled);
        assert!(!fast_disabled.verify_findings);
        assert_eq!(fast_disabled.model.provider, DecisionProvider::Typesafe);

        fs::write(
            dir.path().join(CONFIG_FILE_NAME),
            "[fast_decision_model]\nconcurrency = 0\n",
        )
        .unwrap();
        let err = LoadedConfig::load(dir.path(), None).unwrap_err();
        assert!(matches!(err, ArbitraError::Config(msg) if msg.contains("concurrency")));
    }
}
