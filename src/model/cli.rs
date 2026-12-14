use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::error::{ArbitraError, Result};
use crate::model::{
    DecisionAnswer, DecisionModel, DecisionQuestion, LanguageModel,
    build_structured_decision_request, parse_structured_decision_response, strip_code_fences,
};

pub const NESTED_ENV_VAR: &str = "ARBITRA_NESTED";

pub(crate) fn cli_cache_id(
    provider: &str,
    command: Option<&str>,
    default_command: &str,
    model: Option<&str>,
    effort: Option<&str>,
) -> String {
    let cmd = command
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_command);
    let settings = json!([cmd, model, effort]);
    let hash = Sha256::digest(settings.to_string());
    format!(
        "{provider}:{}:{}",
        model.unwrap_or("default"),
        hex::encode(hash)
    )
}

/// Local Codex CLI backend (`codex exec --ephemeral --ignore-user-config --output-schema ...`).
///
/// Reuses the user's cached `codex login` SSO credentials with zero external API keys.
pub struct CodexCliClient {
    command: String,
    model: Option<String>,
    effort: Option<String>,
    timeout_secs: u64,
    cache_model_id: String,
}

impl CodexCliClient {
    pub fn new(
        command: Option<String>,
        model: Option<String>,
        effort: Option<String>,
        timeout_secs: u64,
    ) -> Self {
        let cmd = command
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "codex".to_string());
        let cache_model_id = cli_cache_id(
            "codex",
            Some(&cmd),
            "codex",
            model.as_deref(),
            effort.as_deref(),
        );
        Self {
            command: cmd,
            model,
            effort,
            timeout_secs,
            cache_model_id,
        }
    }

    async fn run_structured(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        schema: &Value,
    ) -> Result<Value> {
        ensure_not_nested()?;

        let sandbox_dir = TempDir::new()?;
        let schema_path = sandbox_dir.path().join("schema.json");
        let output_path = sandbox_dir.path().join("output.json");
        fs::write(&schema_path, serde_json::to_vec_pretty(schema)?)?;

        let mut cmd = Command::new(&self.command);
        cmd.current_dir(sandbox_dir.path())
            .env(NESTED_ENV_VAR, "1")
            .arg("exec")
            .arg("--ephemeral")
            .arg("--ignore-user-config")
            .arg("--ignore-rules")
            .arg("--skip-git-repo-check")
            .args(["-s", "read-only"])
            .arg("--output-schema")
            .arg(&schema_path)
            .arg("-o")
            .arg(&output_path);

        if let Some(model) = &self.model {
            cmd.args(["-m", model]);
        }
        if let Some(effort) = &self.effort {
            cmd.args(["-c", &format!("model_reasoning_effort={effort}")]);
        }
        cmd.arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().map_err(|err| {
            ArbitraError::Model(format!(
                "failed to spawn '{}' (ensure Codex CLI is installed and authenticated via `codex login`): {err}",
                self.command
            ))
        })?;

        let combined_prompt = format!(
            "{system_prompt}\n\nRespond ONLY with the JSON object matching the output schema. Do not execute commands or read files.\n\n{user_prompt}\n"
        );
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(combined_prompt.as_bytes()).await?;
            stdin.shutdown().await?;
        }

        let output = tokio::time::timeout(
            Duration::from_secs(self.timeout_secs),
            child.wait_with_output(),
        )
        .await
        .map_err(|_| {
            ArbitraError::Model(format!("codex CLI timed out after {}s", self.timeout_secs))
        })??;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Err(ArbitraError::Model(format!(
                "codex CLI exited with {}: {} {}",
                output.status,
                stderr.trim(),
                stdout.trim()
            )));
        }

        let raw = if output_path.exists() {
            fs::read_to_string(&output_path)?
        } else {
            String::from_utf8_lossy(&output.stdout).into_owned()
        };

        let cleaned = strip_code_fences(&raw);
        serde_json::from_str(cleaned).map_err(|err| {
            ArbitraError::Model(format!(
                "codex CLI returned non-JSON structured output: {err}; output: {raw}"
            ))
        })
    }
}

#[async_trait]
impl DecisionModel for CodexCliClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn decide(
        &self,
        state: &Value,
        questions: &BTreeMap<String, DecisionQuestion>,
    ) -> Result<BTreeMap<String, DecisionAnswer>> {
        let (system_prompt, user_prompt, schema) =
            build_structured_decision_request(state, questions)?;
        let value = self
            .run_structured(&system_prompt, &user_prompt, &schema)
            .await?;
        parse_structured_decision_response(&value, questions)
    }
}

#[async_trait]
impl LanguageModel for CodexCliClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn generate_json(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        _schema_name: &str,
        schema: &Value,
    ) -> Result<Value> {
        self.run_structured(system_prompt, user_prompt, schema)
            .await
    }
}

/// Local Antigravity CLI backend (`agy --input-format stream-json --output-format stream-json --json-schema ...`).
///
/// Reuses the user's cached `agy login` SSO credentials with zero external API keys.
pub struct AgyCliClient {
    command: String,
    model: Option<String>,
    effort: Option<String>,
    timeout_secs: u64,
    cache_model_id: String,
}

impl AgyCliClient {
    pub fn new(
        command: Option<String>,
        model: Option<String>,
        effort: Option<String>,
        timeout_secs: u64,
    ) -> Self {
        let cmd = command
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "agy".to_string());
        let cache_model_id = cli_cache_id(
            "agy",
            Some(&cmd),
            "agy",
            model.as_deref(),
            effort.as_deref(),
        );
        Self {
            command: cmd,
            model,
            effort,
            timeout_secs,
            cache_model_id,
        }
    }

    async fn run_structured(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        schema: &Value,
    ) -> Result<Value> {
        ensure_not_nested()?;

        let sandbox_dir = TempDir::new()?;
        let schema_path = sandbox_dir.path().join("schema.json");
        fs::write(&schema_path, serde_json::to_vec_pretty(schema)?)?;

        let mut cmd = Command::new(&self.command);
        cmd.current_dir(sandbox_dir.path())
            .env(NESTED_ENV_VAR, "1")
            .args(["--input-format", "stream-json"])
            .args(["--output-format", "stream-json"])
            .arg("--disable-slash-commands")
            .arg("--json-schema")
            .arg(&schema_path)
            .args(["--print-timeout", &format!("{}s", self.timeout_secs)]);

        if let Some(model) = &self.model {
            cmd.args(["--model", model]);
        }
        if let Some(effort) = &self.effort {
            cmd.args(["--effort", effort]);
        }

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().map_err(|err| {
            ArbitraError::Model(format!(
                "failed to spawn '{}' (ensure Antigravity CLI is installed and authenticated via `agy login`): {err}",
                self.command
            ))
        })?;

        let combined_prompt = format!(
            "{system_prompt}\n\nRespond ONLY with the JSON object matching the schema. Do not call tools or read files.\n\n{user_prompt}"
        );
        let ndjson_line = serde_json::to_string(&json!({
            "event": "user",
            "message": { "content": combined_prompt }
        }))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(ndjson_line.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.shutdown().await?;
        }

        // Allow slight grace period beyond --print-timeout so agy can flush its final JSON result.
        let hard_timeout = Duration::from_secs(self.timeout_secs.saturating_add(15));
        let output = tokio::time::timeout(hard_timeout, child.wait_with_output())
            .await
            .map_err(|_| {
                ArbitraError::Model(format!("agy CLI timed out after {}s", self.timeout_secs))
            })??;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            return Err(ArbitraError::Model(format!(
                "agy CLI exited with {}: {} {}",
                output.status,
                stderr.trim(),
                stdout.trim()
            )));
        }

        extract_agy_structured_output(&stdout)
    }
}

#[async_trait]
impl DecisionModel for AgyCliClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn decide(
        &self,
        state: &Value,
        questions: &BTreeMap<String, DecisionQuestion>,
    ) -> Result<BTreeMap<String, DecisionAnswer>> {
        let (system_prompt, user_prompt, schema) =
            build_structured_decision_request(state, questions)?;
        let value = self
            .run_structured(&system_prompt, &user_prompt, &schema)
            .await?;
        parse_structured_decision_response(&value, questions)
    }
}

#[async_trait]
impl LanguageModel for AgyCliClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn generate_json(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        _schema_name: &str,
        schema: &Value,
    ) -> Result<Value> {
        self.run_structured(system_prompt, user_prompt, schema)
            .await
    }
}

fn extract_agy_structured_output(stdout: &str) -> Result<Value> {
    let mut last_result: Option<Value> = None;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(event) = serde_json::from_str::<Value>(trimmed) {
            if event.get("event").and_then(Value::as_str) == Some("result")
                && let Some(res) = event.get("result")
            {
                last_result = Some(res.clone());
            } else if event.get("status").is_some()
                && (event.get("structured_output").is_some() || event.get("response").is_some())
            {
                // Also tolerate single-object `--output-format json` envelopes.
                last_result = Some(event);
            }
        }
    }

    let result = last_result.ok_or_else(|| {
        ArbitraError::Model(format!(
            "agy CLI output did not contain a terminal result event; stdout: {stdout}"
        ))
    })?;

    if let Some(status) = result.get("status").and_then(Value::as_str)
        && status != "SUCCESS"
    {
        let err_msg = result
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(ArbitraError::Model(format!(
            "agy CLI returned status '{status}': {err_msg}"
        )));
    }

    if let Some(structured) = result.get("structured_output")
        && !structured.is_null()
    {
        return Ok(structured.clone());
    }

    let response = result
        .get("response")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ArbitraError::Model(
                "agy CLI result contained neither structured_output nor response".to_string(),
            )
        })?;
    let cleaned = strip_code_fences(response);
    serde_json::from_str(cleaned).map_err(|err| {
        ArbitraError::Model(format!(
            "agy CLI returned non-JSON response: {err}; response: {response}"
        ))
    })
}

fn ensure_not_nested() -> Result<()> {
    if env::var(NESTED_ENV_VAR).as_deref() == Ok("1") {
        return Err(ArbitraError::Model(
            "refusing recursive CLI model invocation inside nested arbitra subprocess".to_string(),
        ));
    }
    Ok(())
}

/// Local Claude Code CLI backend (`claude -p --output-format json --json-schema ...`).
///
/// Reuses the user's cached `claude` SSO/subscription login with zero external API keys,
/// disabling built-in tools (`--tools ""`) and user MCP configs (`--strict-mcp-config`).
pub struct ClaudeCliClient {
    command: String,
    model: Option<String>,
    effort: Option<String>,
    timeout_secs: u64,
    cache_model_id: String,
}

impl ClaudeCliClient {
    pub fn new(
        command: Option<String>,
        model: Option<String>,
        effort: Option<String>,
        timeout_secs: u64,
    ) -> Self {
        let cmd = command
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "claude".to_string());
        let cache_model_id = cli_cache_id(
            "claude",
            Some(&cmd),
            "claude",
            model.as_deref(),
            effort.as_deref(),
        );
        Self {
            command: cmd,
            model,
            effort,
            timeout_secs,
            cache_model_id,
        }
    }

    async fn run_structured(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        schema: &Value,
    ) -> Result<Value> {
        ensure_not_nested()?;

        let sandbox_dir = TempDir::new()?;
        let empty_mcp_path = sandbox_dir.path().join("empty-mcp.json");
        fs::write(&empty_mcp_path, r#"{"mcpServers":{}}"#)?;
        let schema_str = serde_json::to_string(schema)?;

        let mut cmd = Command::new(&self.command);
        cmd.current_dir(sandbox_dir.path())
            .env(NESTED_ENV_VAR, "1")
            .arg("-p")
            .args(["--output-format", "json"])
            .args(["--json-schema", &schema_str])
            .args(["--system-prompt", system_prompt])
            .args(["--tools", ""])
            .arg("--no-session-persistence")
            .arg("--strict-mcp-config")
            .arg("--mcp-config")
            .arg(&empty_mcp_path);

        if let Some(model) = &self.model {
            cmd.args(["--model", model]);
        }
        if let Some(effort) = &self.effort {
            cmd.args(["--effort", effort]);
        }

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().map_err(|err| {
            ArbitraError::Model(format!(
                "failed to spawn '{}' (ensure Claude Code CLI is installed and authenticated): {err}",
                self.command
            ))
        })?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(user_prompt.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.shutdown().await?;
        }

        let output = tokio::time::timeout(
            Duration::from_secs(self.timeout_secs),
            child.wait_with_output(),
        )
        .await
        .map_err(|_| {
            ArbitraError::Model(format!("claude CLI timed out after {}s", self.timeout_secs))
        })??;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            return Err(ArbitraError::Model(format!(
                "claude CLI exited with {}: {} {}",
                output.status,
                stderr.trim(),
                stdout.trim()
            )));
        }

        extract_claude_structured_output(&stdout)
    }
}

#[async_trait]
impl DecisionModel for ClaudeCliClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn decide(
        &self,
        state: &Value,
        questions: &BTreeMap<String, DecisionQuestion>,
    ) -> Result<BTreeMap<String, DecisionAnswer>> {
        let (system_prompt, user_prompt, schema) =
            build_structured_decision_request(state, questions)?;
        let value = self
            .run_structured(&system_prompt, &user_prompt, &schema)
            .await?;
        parse_structured_decision_response(&value, questions)
    }
}

#[async_trait]
impl LanguageModel for ClaudeCliClient {
    fn model_id(&self) -> &str {
        &self.cache_model_id
    }

    async fn generate_json(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        _schema_name: &str,
        schema: &Value,
    ) -> Result<Value> {
        self.run_structured(system_prompt, user_prompt, schema)
            .await
    }
}

fn extract_claude_structured_output(stdout: &str) -> Result<Value> {
    let envelope: Value = serde_json::from_str(stdout.trim()).map_err(|err| {
        ArbitraError::Model(format!(
            "failed to parse claude CLI JSON envelope: {err}; stdout: {stdout}"
        ))
    })?;

    if envelope.get("is_error").and_then(Value::as_bool) == Some(true) {
        let msg = envelope
            .get("result")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(ArbitraError::Model(format!(
            "claude CLI returned error: {msg}"
        )));
    }

    if let Some(structured) = envelope.get("structured_output")
        && !structured.is_null()
    {
        return Ok(structured.clone());
    }

    let result_text = envelope
        .get("result")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ArbitraError::Model(
                "claude CLI output contained neither structured_output nor result".to_string(),
            )
        })?;
    let cleaned = strip_code_fences(result_text);
    serde_json::from_str(cleaned).map_err(|err| {
        ArbitraError::Model(format!(
            "claude CLI returned non-JSON result: {err}; result: {result_text}"
        ))
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn sample_questions() -> BTreeMap<String, DecisionQuestion> {
        let mut criteria = BTreeMap::new();
        criteria.insert("compliant".into(), "ok".into());
        criteria.insert("violation".into(), "bad".into());
        criteria.insert("not-applicable".into(), "na".into());
        criteria.insert("inconclusive".into(), "idk".into());
        let mut q = BTreeMap::new();
        q.insert(
            "no-raw-tag".into(),
            DecisionQuestion {
                instructions: "check tag".into(),
                criteria,
            },
        );
        q
    }

    #[test]
    fn cache_distinguishes_cli_command_model_and_effort() {
        let id = |command: &str, model: Option<&str>, effort: &str| {
            let cli = CodexCliClient::new(
                Some(command.into()),
                model.map(str::to_owned),
                Some(effort.into()),
                30,
            );
            DecisionModel::model_id(&cli).to_owned()
        };
        let default = id("codex", None, "low");
        assert_ne!(default, id("codex", None, "high"));
        assert_ne!(default, id("/custom/codex", None, "low"));
        assert_ne!(default, id("codex", Some("default"), "low"));
    }

    #[tokio::test]
    async fn codex_cli_client_passes_schema_and_reads_output_file() {
        let dir = TempDir::new().unwrap();
        let script = dir.path().join("fake-codex.sh");
        fs::write(
            &script,
            r#"#!/bin/sh
set -eu
OUT=""
SCHEMA=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    -o) OUT="$2"; shift 2 ;;
    --output-schema) SCHEMA="$2"; shift 2 ;;
    *) shift ;;
  esac
done
[ "${ARBITRA_NESTED:-0}" = "1" ] || exit 41
[ -f "$SCHEMA" ] || exit 42
grep -q '"evidence"' "$SCHEMA" || exit 43
grep -q '"suggestion"' "$SCHEMA" || exit 44
grep -q '"additionalEvidence"' "$SCHEMA" || exit 45
cat >/dev/null
cat <<'JSON' > "$OUT"
{"answers":{"no-raw-tag":{"choice":"violation","probabilities":{"compliant":0.05,"violation":0.9,"not-applicable":0.03,"inconclusive":0.02},"rationale":"Used _tag directly.","evidence":"x._tag === 'Err'","additionalEvidence":["y._tag === 'Err'"],"suggestion":"Use the guard."}}}
JSON
"#,
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let client = CodexCliClient::new(
            Some(script.to_string_lossy().into_owned()),
            Some("gpt-5.4-mini".into()),
            Some("low".into()),
            15,
        );
        assert!(DecisionModel::model_id(&client).starts_with("codex:gpt-5.4-mini:"));

        let answers = client
            .decide(
                &json!({"source":{"text":"x._tag === 'Err'\ny._tag === 'Err'"}}),
                &sample_questions(),
            )
            .await
            .unwrap();
        assert_eq!(answers["no-raw-tag"].choice, "violation");
        assert_eq!(
            answers["no-raw-tag"].rationale.as_deref(),
            Some("Used _tag directly.")
        );
        assert_eq!(
            answers["no-raw-tag"].evidence.as_deref(),
            Some("x._tag === 'Err'")
        );
        assert_eq!(
            answers["no-raw-tag"].additional_evidence,
            ["y._tag === 'Err'"]
        );
        assert_eq!(
            answers["no-raw-tag"].suggestion.as_deref(),
            Some("Use the guard.")
        );
    }

    #[tokio::test]
    async fn agy_cli_client_streams_ndjson_and_extracts_structured_output() {
        let dir = TempDir::new().unwrap();
        let script = dir.path().join("fake-agy.sh");
        fs::write(
            &script,
            r#"#!/bin/sh
set -eu
SCHEMA=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --json-schema) SCHEMA="$2"; shift 2 ;;
    *) shift ;;
  esac
done
[ "${ARBITRA_NESTED:-0}" = "1" ] || exit 51
[ -f "$SCHEMA" ] || exit 52
read -r LINE
echo '{"event":"init","conversation_id":"c1","init":{"cwd":"/tmp"}}'
echo '{"event":"result","result":{"status":"SUCCESS","structured_output":{"answers":{"no-raw-tag":{"choice":"compliant","probabilities":{"compliant":0.97,"violation":0.01,"not-applicable":0.01,"inconclusive":0.01},"rationale":"Guard used."}}}}}'
"#,
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let client = AgyCliClient::new(
            Some(script.to_string_lossy().into_owned()),
            None,
            Some("low".into()),
            15,
        );
        assert!(DecisionModel::model_id(&client).starts_with("agy:default:"));

        let answers = client
            .decide(&json!({"source":{"text":"isErr(x)"}}), &sample_questions())
            .await
            .unwrap();
        assert_eq!(answers["no-raw-tag"].choice, "compliant");
    }

    #[tokio::test]
    async fn claude_cli_client_disables_tools_and_extracts_structured_output() {
        let dir = TempDir::new().unwrap();
        let script = dir.path().join("fake-claude.sh");
        fs::write(
            &script,
            r#"#!/bin/sh
set -eu
HAS_SCHEMA=0
HAS_STRICT_MCP=0
HAS_NO_PERSIST=0
HAS_EMPTY_TOOLS=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --json-schema) HAS_SCHEMA=1; shift 2 ;;
    --strict-mcp-config) HAS_STRICT_MCP=1; shift ;;
    --no-session-persistence) HAS_NO_PERSIST=1; shift ;;
    --tools) [ "$2" = "" ] && HAS_EMPTY_TOOLS=1; shift 2 ;;
    --system-prompt|--output-format|--mcp-config|--model|--effort) shift 2 ;;
    *) shift ;;
  esac
done
[ "${ARBITRA_NESTED:-0}" = "1" ] || exit 61
[ "$HAS_SCHEMA" = "1" ] || exit 62
[ "$HAS_STRICT_MCP" = "1" ] || exit 63
[ "$HAS_NO_PERSIST" = "1" ] || exit 64
[ "$HAS_EMPTY_TOOLS" = "1" ] || exit 65
cat >/dev/null
echo '{"type":"result","subtype":"success","is_error":false,"structured_output":{"answers":{"no-raw-tag":{"choice":"violation","probabilities":{"compliant":0.02,"violation":0.95,"not-applicable":0.02,"inconclusive":0.01},"rationale":"Manual _tag comparison."}}}}'
"#,
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let client = ClaudeCliClient::new(
            Some(script.to_string_lossy().into_owned()),
            Some("haiku".into()),
            Some("low".into()),
            15,
        );
        assert!(DecisionModel::model_id(&client).starts_with("claude:haiku:"));

        let answers = client
            .decide(
                &json!({"source":{"text":"x._tag === 'Err'"}}),
                &sample_questions(),
            )
            .await
            .unwrap();
        assert_eq!(answers["no-raw-tag"].choice, "violation");
        assert_eq!(
            answers["no-raw-tag"].rationale.as_deref(),
            Some("Manual _tag comparison.")
        );
    }
}
