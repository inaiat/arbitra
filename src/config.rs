use std::borrow::Cow;
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{ArbitraError, Result};

pub const CONFIG_FILE_NAME: &str = "arbitra.toml";
pub const CONFIG_FILE_NAMES: &[&str] = &["arbitra.toml", "arbitra.jsonc", "arbitra.json"];
pub const CONFIG_SCHEMA_URL: &str = "https://inaiat.github.io/arbitra/schema.json";
pub const STATE_DIR_NAME: &str = ".arbitra";
pub const STATE_GITIGNORE: &str = "# Automatically created by arbitra.\n*\n";
pub const DEFAULT_CONFIG_TEMPLATE: &str = include_str!("../arbitra.example.toml");
pub const DEFAULT_CONFIG_JSONC_TEMPLATE: &str = r#"{
  "$schema": "https://inaiat.github.io/arbitra/schema.json",
  // Directories containing trait Markdown files (later entries override earlier ones by name).
  "trait_dirs": [".agents/traits"],
  // Additional glob patterns excluded from checks (gitignored files are excluded by default).
  "excludes": [
    "**/dist/**",
    "**/target/**",
    "**/coverage/**",
    "**/node_modules/**",
    "**/.arbitra/**",
  ],
  "exclude_gitignored": true,
  "execution": {
    "decision_concurrency": 4,
    "max_traits_per_batch": 16,
    "max_batch_bytes": 24000,
    "chunk_lines": 200,
    // Extra lines per side and up to this many earlier import or alias lines (0 disables both).
    "context_lines": 12,
    // Local review summaries and per-range decisions (0 disables new records).
    "history_limit": 100,
    "cache_path": ".arbitra/cache.sqlite",
  },
  "decision_model": {
    "provider": "codex",
    // "model": "gpt-5.4-mini",
    // "effort": "low",
  },
  // Optional two-stage fast tier for atomic traits marked `tier: fast`:
  // "fast_decision_model": {
  //   "enabled": true,
  //   "provider": "openrouter-decisions",
  //   "model": "~typesafe/jev-latest",
  //   "api_key_env": "OPENROUTER_API_KEY",
  //   "concurrency": 16,
  //   "verify_findings": true,
  // },
  "language_model": {
    "provider": "codex",
  },
  "security": {
    // Optional host allowlist for HTTP providers (also configurable via ARBITRA_ALLOWED_HOSTS).
    "allowed_hosts": [],
  },
}
"#;
pub const DEFAULT_CONFIG_JSON_TEMPLATE: &str = r#"{
  "$schema": "https://inaiat.github.io/arbitra/schema.json",
  "trait_dirs": [
    ".agents/traits"
  ],
  "excludes": [
    "**/dist/**",
    "**/target/**",
    "**/coverage/**",
    "**/node_modules/**",
    "**/.arbitra/**"
  ],
  "exclude_gitignored": true,
  "execution": {
    "decision_concurrency": 4,
    "max_traits_per_batch": 16,
    "max_batch_bytes": 24000,
    "chunk_lines": 200,
    "context_lines": 12,
    "history_limit": 100,
    "cache_path": ".arbitra/cache.sqlite"
  },
  "decision_model": {
    "provider": "codex"
  },
  "language_model": {
    "provider": "codex"
  },
  "security": {
    "allowed_hosts": []
  }
}
"#;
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

/// Top-level Arbitra project configuration (`arbitra.toml`, `arbitra.jsonc`, or `arbitra.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Optional JSON Schema URI for editor autocomplete and validation (JSON/JSONC).
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// Ordered trait directories; later entries override earlier ones by name and the last entry is writable.
    #[schemars(length(min = 1))]
    pub trait_dirs: Vec<PathBuf>,
    /// Additional glob patterns always excluded from checks (`.git`, `.worktrees`, and `.arbitra` are always excluded).
    pub excludes: Vec<String>,
    /// Skip untracked gitignored files while still recovering tracked files via `git ls-files`.
    pub exclude_gitignored: bool,
    /// Chunking, concurrency, history, and SQLite cache settings.
    pub execution: ExecutionConfig,
    /// Primary decision model used to evaluate code chunks against traits and classify trait relationships.
    pub decision_model: DecisionModelConfig,
    /// Optional fast-tier decision model for atomic traits marked `tier: fast` (falls back transparently to `decision_model`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_decision_model: Option<FastDecisionModelConfig>,
    /// Language model used to decompose compound traits and synthesize reconciled Markdown during `derive_trait`.
    pub language_model: LanguageModelConfig,
    /// Outbound HTTP endpoint security policies.
    pub security: SecurityConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema: None,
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

/// Chunking, batching, concurrency, history, and SQLite cache settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ExecutionConfig {
    /// Maximum concurrent decision-model batch requests (`>= 1`).
    #[schemars(range(min = 1))]
    pub decision_concurrency: usize,
    /// Maximum uncached traits grouped into a single model call per chunk (`>= 1`).
    #[schemars(range(min = 1))]
    pub max_traits_per_batch: usize,
    /// Byte budget for serialized chunk payload plus trait questions (`>= 1024`).
    #[schemars(range(min = 1024))]
    pub max_batch_bytes: usize,
    /// Target review lines per chunk before Tree-sitter boundary alignment (`>= 1`).
    #[schemars(range(min = 1))]
    pub chunk_lines: usize,
    /// Neighboring lines per side (`contextBefore`/`contextAfter`) and line cap for distant `source.bindings` (`0` disables both).
    pub context_lines: usize,
    /// Maximum completed reviews retained in `check_history` (`0` disables history recording).
    pub history_limit: u32,
    /// SQLite file path for cached assessments and run history (resolved relative to project root).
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

/// Supported backend providers for `[decision_model]` and `[fast_decision_model]`.
#[allow(clippy::doc_markdown)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum DecisionProvider {
    /// Any OpenAI-compatible HTTP chat-completions gateway (OpenAI, Ollama, vLLM, OpenRouter chat, corporate proxies).
    OpenaiCompatible,
    /// OpenRouter Decisions API (e.g. `~typesafe/jev-latest`).
    OpenrouterDecisions,
    /// Native TypeSafe AI System One Decisions API (`https://api.typesafe.ai/v1/systemone`).
    Typesafe,
    /// Local Codex CLI (`codex login` SSO, zero API keys).
    Codex,
    /// Local Antigravity CLI (`agy login` SSO, zero API keys).
    Agy,
    /// Local Claude Code CLI (`claude` login/SSO, zero API keys).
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

/// Supported backend providers for `[language_model]` (trait decomposition and synthesis).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LanguageProvider {
    /// Any OpenAI-compatible HTTP chat-completions gateway.
    OpenaiCompatible,
    /// Local Codex CLI (`codex login` SSO, zero API keys).
    Codex,
    /// Local Antigravity CLI (`agy login` SSO, zero API keys).
    Agy,
    /// Local Claude Code CLI (`claude` login/SSO, zero API keys).
    Claude,
}

impl LanguageProvider {
    pub fn is_http(self) -> bool {
        matches!(self, Self::OpenaiCompatible)
    }
}

/// Configuration for `[decision_model]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DecisionModelConfig {
    /// Decision model provider.
    pub provider: DecisionProvider,
    /// Optional HTTP base URL override (for `openai-compatible`, `typesafe`, or `openrouter-decisions`).
    pub base_url: Option<String>,
    /// Model identifier; optional for CLI providers (`codex`, `agy`, `claude`) to use the CLI default.
    pub model: Option<String>,
    /// Name of the environment variable containing the Bearer token for HTTP providers.
    pub api_key_env: Option<String>,
    /// Send strict `json_schema` `response_format` on `openai-compatible` endpoints (`false` falls back to `json_object`).
    pub strict_json_schema: bool,
    /// Optional executable path override for CLI providers (`codex`, `agy`, `claude`).
    pub command: Option<String>,
    /// Optional reasoning effort passed to CLI providers (e.g. `low`, `medium`, `high`).
    pub effort: Option<String>,
    /// Extra HTTP headers with `${VAR_NAME}` placeholder expansion from process env or project `.env`.
    pub headers: BTreeMap<String, String>,
    /// Request or subprocess timeout in seconds (`>= 1`).
    #[schemars(range(min = 1))]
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

fn default_fast_provider() -> DecisionProvider {
    DecisionProvider::OpenrouterDecisions
}

fn default_timeout_secs() -> u64 {
    120
}

/// Optional fast-tier decision model configuration for atomic traits marked `tier: fast`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "FastDecisionModelConfig")]
struct RawFastDecisionModelConfig {
    /// Enable routing `tier: fast` traits to this model. Set `false` to disable without removing settings.
    #[serde(default = "default_true")]
    enabled: bool,
    /// Optional concurrency override for fast-tier calls (defaults to `execution.decision_concurrency`; `>= 1`).
    #[serde(default)]
    #[schemars(range(min = 1))]
    concurrency: Option<usize>,
    /// Confirm every fast-tier `violation` / `inconclusive` with `decision_model` to clear false positives and attach quotes, line spans, rationales, and suggestions.
    #[serde(default = "default_true")]
    verify_findings: bool,
    /// Fast-tier decision provider (defaults to `openrouter-decisions`).
    #[serde(default = "default_fast_provider")]
    provider: DecisionProvider,
    /// Optional HTTP base URL override.
    #[serde(default)]
    base_url: Option<String>,
    /// Model identifier (defaults to `~typesafe/jev-latest` for `openrouter-decisions`, `jev-latest` for `typesafe`).
    #[serde(default)]
    model: Option<String>,
    /// Name of the environment variable containing the Bearer token (falls back to `decision_model` if unset).
    #[serde(default)]
    api_key_env: Option<String>,
    /// Send strict `json_schema` `response_format` on `openai-compatible` endpoints.
    #[serde(default = "default_true")]
    strict_json_schema: bool,
    /// Optional executable path override for CLI providers.
    #[serde(default)]
    command: Option<String>,
    /// Optional reasoning effort passed to CLI providers.
    #[serde(default)]
    effort: Option<String>,
    /// Extra HTTP headers with `${VAR_NAME}` placeholder expansion.
    #[serde(default)]
    headers: BTreeMap<String, String>,
    /// Request or subprocess timeout in seconds (`>= 1`).
    #[serde(default = "default_timeout_secs")]
    #[schemars(range(min = 1))]
    timeout_secs: u64,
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

impl JsonSchema for FastDecisionModelConfig {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("FastDecisionModelConfig")
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        RawFastDecisionModelConfig::json_schema(generator)
    }
}

impl From<RawFastDecisionModelConfig> for FastDecisionModelConfig {
    fn from(raw: RawFastDecisionModelConfig) -> Self {
        Self {
            enabled: raw.enabled,
            concurrency: raw.concurrency,
            verify_findings: raw.verify_findings,
            model: DecisionModelConfig {
                provider: raw.provider,
                base_url: raw.base_url,
                model: raw.model,
                api_key_env: raw.api_key_env,
                strict_json_schema: raw.strict_json_schema,
                command: raw.command,
                effort: raw.effort,
                headers: raw.headers,
                timeout_secs: raw.timeout_secs,
            },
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

/// Configuration for `[language_model]` (trait decomposition and reconciliation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct LanguageModelConfig {
    /// Language model provider.
    pub provider: LanguageProvider,
    /// Optional HTTP base URL override (for `openai-compatible`).
    pub base_url: Option<String>,
    /// Model identifier; optional for CLI providers (`codex`, `agy`, `claude`) to use the CLI default.
    pub model: Option<String>,
    /// Name of the environment variable containing the Bearer token for HTTP providers.
    pub api_key_env: Option<String>,
    /// Send strict `json_schema` `response_format` on `openai-compatible` endpoints.
    pub strict_json_schema: bool,
    /// Optional executable path override for CLI providers (`codex`, `agy`, `claude`).
    pub command: Option<String>,
    /// Optional reasoning effort passed to CLI providers (e.g. `low`, `medium`, `high`).
    pub effort: Option<String>,
    /// Extra HTTP headers with `${VAR_NAME}` placeholder expansion from process env or project `.env`.
    pub headers: BTreeMap<String, String>,
    /// Request or subprocess timeout in seconds (`>= 1`).
    #[schemars(range(min = 1))]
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

/// Outbound HTTP endpoint allowlist configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SecurityConfig {
    /// Allowed hostnames or wildcard patterns (e.g. `*.corp.local`) for HTTP model endpoints; enforced alongside `ARBITRA_ALLOWED_HOSTS`.
    pub allowed_hosts: Vec<String>,
}

/// Generate the canonical JSON Schema covering `arbitra.toml`, `arbitra.jsonc`, and `arbitra.json`.
pub fn config_json_schema() -> serde_json::Value {
    let mut value =
        serde_json::to_value(schemars::schema_for!(Config)).expect("Config schema serializes");
    if let Some(obj) = value.as_object_mut() {
        obj.insert(
            "$id".to_string(),
            serde_json::Value::String(CONFIG_SCHEMA_URL.to_string()),
        );
        obj.insert(
            "title".to_string(),
            serde_json::Value::String("Arbitra Configuration".to_string()),
        );
    }
    value
}

/// Render the canonical JSON Schema as formatted JSON with a trailing newline.
pub fn config_json_schema_pretty() -> Result<String> {
    Ok(format!(
        "{}\n",
        serde_json::to_string_pretty(&config_json_schema())?
    ))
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
    /// Discover the project root from `start_dir`, parse `.env` if present, and parse
    /// `arbitra.toml`, `arbitra.jsonc`, or `arbitra.json`.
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
            let found = find_config_in_dir(&root)?;
            (root, found)
        };

        // Parse .env into project-local storage without mutating the global process environment.
        let dotenv = load_dotenv_map(&project_root.join(".env"))?;

        let config = if let Some(path) = &config_path {
            let raw = fs::read_to_string(path).map_err(|err| {
                ArbitraError::Config(format!("failed to read {}: {err}", path.display()))
            })?;
            parse_config_file(path, &raw)?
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

/// Locate a single Arbitra config file (`arbitra.toml`, `arbitra.jsonc`, or `arbitra.json`)
/// inside `dir`. Returns an error if multiple config files coexist in the same directory.
pub fn find_config_in_dir(dir: &Path) -> Result<Option<PathBuf>> {
    let mut found = Vec::new();
    for name in CONFIG_FILE_NAMES {
        let candidate = dir.join(name);
        if candidate.is_file() {
            found.push(candidate);
        }
    }
    match found.len() {
        0 => Ok(None),
        1 => Ok(found.into_iter().next()),
        _ => {
            let names: Vec<String> = found
                .iter()
                .filter_map(|p| p.file_name().and_then(OsStr::to_str).map(str::to_owned))
                .collect();
            Err(ArbitraError::Config(format!(
                "multiple Arbitra config files found in {}: {}; keep only one",
                dir.display(),
                names.join(", ")
            )))
        }
    }
}

pub fn find_project_root(start_dir: &Path) -> PathBuf {
    let mut current = Some(start_dir);
    let mut git_root = None;

    while let Some(dir) = current {
        if CONFIG_FILE_NAMES
            .iter()
            .any(|name| dir.join(name).is_file())
        {
            return dir.to_path_buf();
        }
        if git_root.is_none() && dir.join(".git").exists() {
            git_root = Some(dir.to_path_buf());
        }
        current = dir.parent();
    }

    git_root.unwrap_or_else(|| start_dir.to_path_buf())
}

fn parse_config_file(path: &Path, raw: &str) -> Result<Config> {
    let content = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let ext = path
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("json") => serde_json::from_str::<Config>(content).map_err(|err| {
            ArbitraError::Config(format!("invalid JSON in {}: {err}", path.display()))
        }),
        Some("jsonc") => {
            let cleaned = strip_jsonc(content).map_err(|msg| {
                ArbitraError::Config(format!("invalid JSONC in {}: {msg}", path.display()))
            })?;
            serde_json::from_str::<Config>(&cleaned).map_err(|err| {
                ArbitraError::Config(format!("invalid JSONC in {}: {err}", path.display()))
            })
        }
        _ => toml::from_str::<Config>(content).map_err(|err| {
            ArbitraError::Config(format!("invalid TOML in {}: {err}", path.display()))
        }),
    }
}

/// Strip `//` line comments, `/* ... */` block comments, and trailing commas before `}` / `]`
/// while preserving string literals and newline counts for accurate parse diagnostics.
fn strip_jsonc(input: &str) -> std::result::Result<String, &'static str> {
    let without_comments = strip_jsonc_comments(input)?;
    Ok(strip_jsonc_trailing_commas(&without_comments))
}

fn strip_jsonc_comments(input: &str) -> std::result::Result<String, &'static str> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;

    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        if ch == '"' {
            in_string = true;
            out.push(ch);
            continue;
        }

        if ch == '/' {
            match chars.peek().copied() {
                Some('/') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if next == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                    continue;
                }
                Some('*') => {
                    chars.next();
                    let mut closed = false;
                    while let Some(next) = chars.next() {
                        if next == '\n' {
                            out.push('\n');
                        } else if next == '*' && chars.peek() == Some(&'/') {
                            chars.next();
                            closed = true;
                            break;
                        }
                    }
                    if !closed {
                        return Err("unterminated block comment");
                    }
                    continue;
                }
                _ => {}
            }
        }

        out.push(ch);
    }

    Ok(out)
}

fn strip_jsonc_trailing_commas(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_string = false;
    let mut escaped = false;

    for (idx, ch) in input.char_indices() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        if ch == '"' {
            in_string = true;
            out.push(ch);
            continue;
        }

        if ch == ',' {
            let next_non_ws = input[idx + 1..].chars().find(|c| !c.is_ascii_whitespace());
            if matches!(next_non_ws, Some('}' | ']')) {
                continue;
            }
        }

        out.push(ch);
    }

    out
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
    if let Some(fast) = &config.fast_decision_model {
        if fast.concurrency == Some(0) {
            return Err(ArbitraError::Config(
                "fast_decision_model.concurrency must be >= 1".to_string(),
            ));
        }
        if fast.model.timeout_secs == 0 {
            return Err(ArbitraError::Config(
                "fast_decision_model.timeout_secs must be >= 1".to_string(),
            ));
        }
    }
    if config.decision_model.timeout_secs == 0 {
        return Err(ArbitraError::Config(
            "decision_model.timeout_secs must be >= 1".to_string(),
        ));
    }
    if config.language_model.timeout_secs == 0 {
        return Err(ArbitraError::Config(
            "language_model.timeout_secs must be >= 1".to_string(),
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

    #[test]
    fn checked_in_schema_json_matches_generated_schema() {
        let checked_in = include_str!("../schema.json").replace("\r\n", "\n");
        let generated = config_json_schema_pretty().unwrap();
        assert_eq!(
            checked_in, generated,
            "schema.json is out of date; regenerate with `cargo run -- schema > schema.json`"
        );
    }

    #[test]
    fn loads_json_and_jsonc_templates_with_schema_and_comments() {
        // Default JSONC and JSON templates must match Config::default() (plus $schema URI).
        for (name, template) in [
            ("arbitra.jsonc", DEFAULT_CONFIG_JSONC_TEMPLATE),
            ("arbitra.json", DEFAULT_CONFIG_JSON_TEMPLATE),
        ] {
            let dir = TempDir::new().unwrap();
            let sub = dir.path().join("packages/app");
            fs::create_dir_all(&sub).unwrap();
            fs::write(dir.path().join(name), template).unwrap();

            let loaded = LoadedConfig::load(&sub, None).unwrap();
            assert_eq!(loaded.config_path, Some(dir.path().join(name)));
            assert_eq!(loaded.config.schema.as_deref(), Some(CONFIG_SCHEMA_URL));
            let mut without_schema = loaded.config.clone();
            without_schema.schema = None;
            assert_eq!(without_schema, Config::default());
        }

        // JSONC preserves URLs and comment-like tokens inside strings while stripping comments & trailing commas.
        let dir = TempDir::new().unwrap();
        let jsonc = r#"{
            "$schema": "https://inaiat.github.io/arbitra/schema.json",
            /* Block comment spanning
               multiple lines */
            "decision_model": {
                "provider": "openai-compatible", // trailing comment
                "base_url": "https://llm.internal.example/v1", // URL contains `//`
                "model": "qwen/*literal*/",
                "headers": {
                    "X-Note": "keep, trailing comma in string",
                },
            },
            "fast_decision_model": {
                "concurrency": 12,
                /* comment between comma and closing brace */
            },
        }"#;
        fs::write(dir.path().join("arbitra.jsonc"), format!("\u{feff}{jsonc}")).unwrap();
        let loaded = LoadedConfig::load(dir.path(), None).unwrap();
        assert_eq!(
            loaded.config.decision_model.provider,
            DecisionProvider::OpenaiCompatible
        );
        assert_eq!(
            loaded.config.decision_model.base_url.as_deref(),
            Some("https://llm.internal.example/v1")
        );
        assert_eq!(
            loaded.config.decision_model.model.as_deref(),
            Some("qwen/*literal*/")
        );
        assert_eq!(
            loaded
                .config
                .fast_decision_model
                .as_ref()
                .and_then(|f| f.concurrency),
            Some(12)
        );

        // Unterminated block comment in JSONC fails with a clear error.
        fs::write(dir.path().join("arbitra.jsonc"), "{\n/* unclosed\n").unwrap();
        let err = LoadedConfig::load(dir.path(), None).unwrap_err();
        assert!(matches!(err, ArbitraError::Config(msg) if msg.contains("unterminated")));

        // Strict .json rejects JSONC comments.
        let strict_dir = TempDir::new().unwrap();
        fs::write(
            strict_dir.path().join("arbitra.json"),
            "{ // comment not allowed in strict json\n}\n",
        )
        .unwrap();
        let err = LoadedConfig::load(strict_dir.path(), None).unwrap_err();
        assert!(matches!(err, ArbitraError::Config(msg) if msg.contains("invalid JSON")));
    }

    #[test]
    fn rejects_unknown_config_keys_and_multiple_config_files() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("arbitra.toml"),
            "[execution]\nunknown_option = 42\n",
        )
        .unwrap();
        let err = LoadedConfig::load(dir.path(), None).unwrap_err();
        assert!(matches!(err, ArbitraError::Config(msg) if msg.contains("unknown field")));

        fs::remove_file(dir.path().join("arbitra.toml")).unwrap();
        fs::write(
            dir.path().join("arbitra.jsonc"),
            "{ \"fast_decision_model\": { \"bogus_flag\": true } }\n",
        )
        .unwrap();
        let err = LoadedConfig::load(dir.path(), None).unwrap_err();
        assert!(matches!(err, ArbitraError::Config(msg) if msg.contains("unknown field")));

        // Multiple config files in the same directory fail fast.
        fs::write(
            dir.path().join("arbitra.toml"),
            "exclude_gitignored = true\n",
        )
        .unwrap();
        let err = LoadedConfig::load(dir.path(), None).unwrap_err();
        assert!(
            matches!(err, ArbitraError::Config(msg) if msg.contains("multiple Arbitra config files"))
        );
    }
}
