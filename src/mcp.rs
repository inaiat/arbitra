use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use schemars::schema_for;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{Notify, mpsc, oneshot};

use crate::cache::EvalCache;
use crate::config::LoadedConfig;
use crate::engine::derive::{
    ApprovalDecision, ApprovalHandler, ApprovalRequest, DeriveContext, DeriveParams,
    PendingApproval, derive_trait,
};
use crate::engine::evaluate::{CheckContext, CheckParams, check_traits};
use crate::error::{ArbitraError, Result};
use crate::files::ensure_includes_within_root;
use crate::model::cli::NESTED_ENV_VAR;
use crate::model::{
    DecisionModel, FastDecisionRuntime, LanguageModel, build_decision_model,
    build_fast_decision_model, build_language_model,
};
use crate::store::TraitStore;

const SUPPORTED_PROTOCOL_VERSIONS: &[&str] =
    &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const SERVER_INSTRUCTIONS: &str = "\
Use `derive_trait` to capture durable coding preferences from user corrections, approved alternative idioms, or stated conventions, \
and `check_traits` to review edited project files against stored traits. \
Evaluate the full exchange across turns before finishing: when a reusable preference emerges (even without the words 'always' or 'trait'), \
apply and verify code changes first, then proactively call `derive_trait` rather than merely mentioning it. \
Always pass `projectRoot` when working in a repository different from the MCP process working directory. \
Call `derive_trait` without `approved: true` first: clients supporting MCP elicitation forms prompt the user natively; \
on `ApprovalRequired`, show the complete preview and only after explicit approval retry the unchanged proposal with `approved: true` and that exact `approvalId`. \
On `RevisionRequired`, revise the proposal using the returned feedback (or ask what to change) before retrying. \
Check `summary.status` on every `check_traits` result (zero assessments is not a clean pass) and never silence findings by weakening traits or adding ignore directives without justified user approval.";

const EMPTY_REVISION_GUIDANCE: &str = "\
Ask the user for revision details using an interactive question with free-text input. \
Keep this proposal pending; do not infer approval or cancel it because of a related follow-up task.";

pub struct McpRuntime {
    pub loaded: LoadedConfig,
    pub cwd: PathBuf,
    pub store: TraitStore,
    pub pending_approval: Mutex<HashMap<String, PendingApproval>>,
    pub cache: EvalCache,
    pub decision_model: Arc<dyn DecisionModel>,
    pub fast_decision_model: Option<FastDecisionRuntime>,
    pub language_model: Arc<dyn LanguageModel>,
}

pub enum McpState {
    /// Dynamic multi-repo runtime resolver (default for `arbitra mcp`).
    Dynamic {
        default_cwd: PathBuf,
        explicit_config: Option<PathBuf>,
        runtimes: Mutex<HashMap<PathBuf, Arc<McpRuntime>>>,
    },
    /// Pre-built single runtime (used in unit tests).
    Fixed(Arc<McpRuntime>),
    /// Nested invocation guard when `ARBITRA_NESTED=1` is set inside child CLI processes.
    NestedNoOp,
}

impl McpState {
    pub fn new(default_cwd: PathBuf, explicit_config: Option<PathBuf>) -> Self {
        if env::var(NESTED_ENV_VAR).as_deref() == Ok("1") {
            return Self::NestedNoOp;
        }
        Self::Dynamic {
            default_cwd,
            explicit_config,
            runtimes: Mutex::new(HashMap::new()),
        }
    }

    fn resolve_explicit_root(&self, requested_root: Option<&str>) -> Option<PathBuf> {
        let raw = requested_root.map(str::trim).filter(|s| !s.is_empty())?;
        let path = PathBuf::from(raw);
        if path.is_absolute() {
            return Some(path);
        }
        match self {
            Self::Dynamic { default_cwd, .. } => Some(default_cwd.join(path)),
            Self::Fixed(rt) => Some(rt.cwd.join(path)),
            Self::NestedNoOp => Some(path),
        }
    }

    fn resolve_runtime(
        &self,
        requested_root: Option<&str>,
        include_hints: &[String],
    ) -> Result<Arc<McpRuntime>> {
        match self {
            Self::Fixed(rt) => Ok(Arc::clone(rt)),
            Self::NestedNoOp => Err(ArbitraError::Model(
                "arbitra MCP tools are disabled inside nested CLI subprocesses".to_string(),
            )),
            Self::Dynamic {
                default_cwd,
                explicit_config,
                runtimes,
            } => {
                let target_dir = if let Some(root) = self.resolve_explicit_root(requested_root) {
                    root
                } else if explicit_config.is_some() {
                    default_cwd.clone()
                } else if let Some(inferred) = infer_dir_from_includes(include_hints) {
                    inferred
                } else {
                    default_cwd.clone()
                };

                // A long-lived MCP session must pick up changes to arbitra.toml, including
                // endpoint changes. Reuse connections only for the same effective config.
                let loaded = LoadedConfig::load(&target_dir, explicit_config.as_deref())?;
                let cache_key = loaded.project_root.clone();
                let mut guard = runtimes.lock().expect("mcp runtime cache poisoned");
                if let Some(existing) = guard.get(&cache_key)
                    && existing.loaded.config == loaded.config
                    && existing.loaded.dotenv == loaded.dotenv
                {
                    return Ok(Arc::clone(existing));
                }

                // An absolute include is a discovery hint, not a new working directory.
                let rt = Arc::new(init_runtime(default_cwd, loaded)?);
                guard.insert(cache_key, Arc::clone(&rt));
                Ok(rt)
            }
        }
    }
}

fn infer_dir_from_includes(includes: &[String]) -> Option<PathBuf> {
    for raw in includes {
        let p = Path::new(raw);
        if p.is_absolute() {
            if p.is_dir() {
                return Some(p.to_path_buf());
            }
            if let Some(parent) = p.parent()
                && parent.exists()
            {
                return Some(parent.to_path_buf());
            }
        }
    }
    None
}

fn init_runtime(start_dir: &Path, loaded: LoadedConfig) -> Result<McpRuntime> {
    let store = TraitStore::with_lock_path(
        loaded.resolved_trait_dirs(),
        loaded.resolved_store_lock_path(),
    )?;
    let cache = EvalCache::open(&loaded.resolved_cache_path())?;
    let decision_model = build_decision_model(&loaded)?;
    let fast_decision_model = build_fast_decision_model(&loaded)?;
    let language_model = build_language_model(&loaded)?;

    let canon_start = std::fs::canonicalize(start_dir).unwrap_or_else(|_| start_dir.to_path_buf());
    let cwd = if canon_start.starts_with(&loaded.project_root) {
        canon_start
    } else {
        loaded.project_root.clone()
    };

    Ok(McpRuntime {
        loaded,
        cwd,
        store,
        pending_approval: Mutex::default(),
        cache,
        decision_model,
        fast_decision_model,
        language_model,
    })
}

#[derive(Debug, Clone)]
struct ClientSession {
    protocol_version: String,
    supports_form_elicitation: bool,
}

impl Default for ClientSession {
    fn default() -> Self {
        Self {
            protocol_version: "2025-03-26".to_string(),
            supports_form_elicitation: false,
        }
    }
}

#[derive(Debug)]
struct ClientRpcResponse {
    result: Option<Value>,
    error: Option<ClientRpcError>,
}

#[derive(Debug)]
struct ClientRpcError {
    code: i64,
    message: String,
}

struct ElicitationBridge {
    session: Arc<Mutex<ClientSession>>,
    outbound_tx: mpsc::UnboundedSender<Value>,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<ClientRpcResponse>>>>,
    next_id: AtomicU64,
}

impl ElicitationBridge {
    fn new(
        session: Arc<Mutex<ClientSession>>,
        outbound_tx: mpsc::UnboundedSender<Value>,
        pending: Arc<Mutex<HashMap<String, oneshot::Sender<ClientRpcResponse>>>>,
    ) -> Self {
        Self {
            session,
            outbound_tx,
            pending,
            next_id: AtomicU64::new(1),
        }
    }

    async fn elicit_form(
        &self,
        message: &str,
        protocol_version: &str,
    ) -> Result<ClientRpcResponse> {
        let seq = self.next_id.fetch_add(1, Ordering::SeqCst);
        let id = format!("arbitra-elicit-{seq}");

        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self
                .pending
                .lock()
                .expect("pending elicitation map poisoned");
            guard.insert(id.clone(), tx);
        }

        let mut params = serde_json::Map::new();
        if protocol_version >= "2025-11-25" {
            params.insert("mode".to_string(), Value::String("form".to_string()));
        }
        params.insert("message".to_string(), Value::String(message.to_string()));
        params.insert(
            "requestedSchema".to_string(),
            json!({
                "type": "object",
                "properties": {
                    "decision": {
                        "type": "string",
                        "title": "Decision",
                        "description": "Approve this exact proposal, request a revision, or skip it.",
                        "enum": ["approve", "revise", "skip"],
                        "default": "approve"
                    },
                    "feedback": {
                        "type": "string",
                        "title": "Feedback (optional)",
                        "description": "Optional revision details or alternative wording."
                    }
                },
                "required": ["decision"]
            }),
        );

        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "elicitation/create",
            "params": Value::Object(params)
        });

        if self.outbound_tx.send(request).is_err() {
            let mut guard = self
                .pending
                .lock()
                .expect("pending elicitation map poisoned");
            guard.remove(&id);
            return Err(ArbitraError::Model(
                "MCP client disconnected while requesting elicitation".to_string(),
            ));
        }

        rx.await.map_err(|_| {
            ArbitraError::Model(
                "MCP client closed connection before answering elicitation".to_string(),
            )
        })
    }
}

#[async_trait]
impl ApprovalHandler for ElicitationBridge {
    async fn request_approval(&self, req: &ApprovalRequest) -> Result<ApprovalDecision> {
        let (supports_form, protocol_version) = {
            let guard = self.session.lock().expect("mcp session mutex poisoned");
            (
                guard.supports_form_elicitation,
                guard.protocol_version.clone(),
            )
        };

        if !supports_form {
            return Ok(ApprovalDecision::ApprovalRequired);
        }

        let Ok(response) = self.elicit_form(&req.message, &protocol_version).await else {
            return Ok(ApprovalDecision::Declined {
                message: "Elicitation cancelled because the MCP client disconnected.".to_string(),
            });
        };

        if let Some(err) = response.error {
            // Gracefully fall back if client rejects elicitation method or parameters.
            if err.code == -32601 || err.code == -32602 {
                return Ok(ApprovalDecision::ApprovalRequired);
            }
            return Err(ArbitraError::Model(format!(
                "MCP elicitation error ({}): {}",
                err.code, err.message
            )));
        }

        let Some(result) = response.result else {
            return Ok(ApprovalDecision::Declined {
                message: "Trait proposal declined (empty elicitation response).".to_string(),
            });
        };

        let action = result
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("cancel");

        match action {
            "accept" => {
                let content = result.get("content").and_then(Value::as_object);
                let decision = content
                    .and_then(|c| c.get("decision"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let feedback = content
                    .and_then(|c| c.get("feedback"))
                    .and_then(Value::as_str)
                    .map_or("", str::trim);

                if decision == "skip" {
                    return Ok(ApprovalDecision::Declined {
                        message: "Trait proposal skipped by user; no files were modified."
                            .to_string(),
                    });
                }
                if decision == "revise" || !feedback.is_empty() {
                    return Ok(ApprovalDecision::RevisionRequired {
                        feedback: if feedback.is_empty() {
                            EMPTY_REVISION_GUIDANCE.to_string()
                        } else {
                            feedback.to_string()
                        },
                    });
                }
                if decision != "approve" {
                    return Ok(ApprovalDecision::Declined {
                        message: "The form did not explicitly approve this proposal.".into(),
                    });
                }
                Ok(ApprovalDecision::Approved)
            }
            "decline" => Ok(ApprovalDecision::Declined {
                message: "Trait proposal declined by user; no files were modified.".to_string(),
            }),
            _ => Ok(ApprovalDecision::Declined {
                message: "Trait proposal cancelled by user; no files were modified.".to_string(),
            }),
        }
    }
}

/// Serve the MCP JSON-RPC 2.0 protocol over standard input/output.
pub async fn serve_stdio(state: McpState) -> Result<()> {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    serve_io(state, stdin, stdout).await
}

/// Serve the bidirectional MCP JSON-RPC 2.0 protocol over arbitrary async reader/writer streams.
pub async fn serve_io<R, W>(state: McpState, reader: R, mut writer: W) -> Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let state = Arc::new(state);
    let session = Arc::new(Mutex::new(ClientSession::default()));
    let pending: Arc<Mutex<HashMap<String, oneshot::Sender<ClientRpcResponse>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let (outbound_tx, mut outbound_rx) = mpsc::unbounded_channel::<Value>();
    let approval: Arc<dyn ApprovalHandler> = Arc::new(ElicitationBridge::new(
        Arc::clone(&session),
        outbound_tx.clone(),
        Arc::clone(&pending),
    ));

    let in_flight = Arc::new(AtomicUsize::new(0));
    let done_notify = Arc::new(Notify::new());
    let mut lines = BufReader::new(reader).lines();
    let mut stdin_eof = false;

    loop {
        if stdin_eof && in_flight.load(Ordering::SeqCst) == 0 {
            while let Ok(msg) = outbound_rx.try_recv() {
                write_value_frame(&mut writer, &msg).await?;
            }
            break;
        }

        tokio::select! {
            biased;
            Some(msg) = outbound_rx.recv() => {
                write_value_frame(&mut writer, &msg).await?;
            }
            line_res = lines.next_line(), if !stdin_eof => {
                if let Some(line) = line_res? {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let raw: Value = match serde_json::from_str(trimmed) {
                        Ok(v) => v,
                        Err(err) => {
                            let _ = outbound_tx.send(json!({
                                "jsonrpc": "2.0",
                                "id": Value::Null,
                                "error": { "code": -32700, "message": format!("parse error: {err}") }
                            }));
                            continue;
                        }
                    };

                    // Client response to a server-initiated request (e.g. `elicitation/create`).
                    if raw.get("method").is_none() {
                        if let Some(id_val) = raw.get("id") {
                            let key = rpc_id_key(id_val);
                            let tx = {
                                let mut guard = pending.lock().expect("pending map poisoned");
                                guard.remove(&key)
                            };
                            if let Some(tx) = tx {
                                let err = raw.get("error").map(|e| ClientRpcError {
                                    code: e.get("code").and_then(Value::as_i64).unwrap_or(-32000),
                                    message: e
                                        .get("message")
                                        .and_then(Value::as_str)
                                        .unwrap_or("unknown error")
                                        .to_string(),
                                });
                                let _ = tx.send(ClientRpcResponse {
                                    result: raw.get("result").cloned(),
                                    error: err,
                                });
                            }
                        }
                        continue;
                    }

                    // Client notification (no `id` -> no response).
                    let Some(id) = raw.get("id").cloned() else {
                        continue;
                    };
                    let method = raw
                        .get("method")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let params = raw.get("params").cloned();

                    // Handle `initialize` synchronously so session capabilities are visible to subsequent messages.
                    if method == "initialize" {
                        let resp = handle_initialize(&session, &id, params.as_ref());
                        let _ = outbound_tx.send(resp);
                        continue;
                    }

                    // Spawn request handling concurrently so stdin stays open for bidirectional elicitation responses.
                    in_flight.fetch_add(1, Ordering::SeqCst);
                    let state_c = Arc::clone(&state);
                    let approval_c = Arc::clone(&approval);
                    let tx_c = outbound_tx.clone();
                    let in_flight_c = Arc::clone(&in_flight);
                    let notify_c = Arc::clone(&done_notify);
                    tokio::spawn(async move {
                        let resp =
                            handle_request(&state_c, &approval_c, &id, &method, params).await;
                        let _ = tx_c.send(resp);
                        if in_flight_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                            notify_c.notify_one();
                        }
                    });
                } else {
                    stdin_eof = true;
                    // Unblock any pending elicitations since no more client responses can arrive.
                    let mut guard = pending.lock().expect("pending map poisoned");
                    guard.clear();
                }
            }
            () = done_notify.notified(), if stdin_eof => {}
        }
    }

    Ok(())
}

fn rpc_id_key(id: &Value) -> String {
    match id {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

async fn write_value_frame<W: AsyncWrite + Unpin>(writer: &mut W, value: &Value) -> Result<()> {
    let encoded = serde_json::to_string(value)?;
    writer.write_all(encoded.as_bytes()).await?;
    writer.write_all(b"\n").await?;
    writer.flush().await?;
    Ok(())
}

fn handle_initialize(
    session: &Arc<Mutex<ClientSession>>,
    id: &Value,
    params: Option<&Value>,
) -> Value {
    let requested = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(Value::as_str);
    let negotiated = requested
        .filter(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(v))
        .unwrap_or("2025-03-26");

    let supports_form = client_supports_form_elicitation(params);
    {
        let mut guard = session.lock().expect("mcp session mutex poisoned");
        guard.protocol_version = negotiated.to_string();
        guard.supports_form_elicitation = supports_form;
    }

    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "protocolVersion": negotiated,
            "capabilities": {
                "tools": { "listChanged": false }
            },
            "serverInfo": {
                "name": "arbitra",
                "version": env!("CARGO_PKG_VERSION")
            },
            "instructions": SERVER_INSTRUCTIONS
        }
    })
}

fn client_supports_form_elicitation(params: Option<&Value>) -> bool {
    let Some(params) = params else {
        return false;
    };

    // OpenCode uses global forms; fall back to ApprovalRequired for clean per-turn interaction.
    let is_opencode = params
        .pointer("/clientInfo/name")
        .and_then(Value::as_str)
        .is_some_and(|n| n.eq_ignore_ascii_case("opencode"))
        || params
            .pointer("/_meta/ai.opencode~1sessionID")
            .and_then(Value::as_str)
            .is_some();
    if is_opencode {
        return false;
    }

    let Some(elicit) = params
        .pointer("/capabilities/elicitation")
        .and_then(Value::as_object)
    else {
        return false;
    };

    // MCP 2025-06-18 uses `elicitation: {}`; MCP 2025-11-25 uses `elicitation: { form: {} }`.
    elicit.contains_key("form") || !elicit.contains_key("url")
}

async fn handle_request(
    state: &McpState,
    approval: &Arc<dyn ApprovalHandler>,
    id: &Value,
    method: &str,
    params: Option<Value>,
) -> Value {
    match method {
        "ping" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        }),
        "tools/list" => {
            let tools = if matches!(state, McpState::NestedNoOp) {
                json!([])
            } else {
                tool_definitions()
            };
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tools }
            })
        }
        "tools/call" => {
            let result = handle_tool_call(state, approval, params).await;
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result
            })
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32601,
                "message": format!("method not found: {method}")
            }
        }),
    }
}

fn tool_definitions() -> Value {
    let derive_schema =
        serde_json::to_value(schema_for!(DeriveParams)).unwrap_or_else(|_| json!({}));
    let check_schema = serde_json::to_value(schema_for!(CheckParams)).unwrap_or_else(|_| json!({}));

    json!([
        {
            "name": "derive_trait",
            "description": "Propose, clarify, or reconcile a reusable coding preference against stored traits. Call first without `approved: true`: clients supporting MCP form elicitation prompt the user natively; on `ApprovalRequired`, show the full preview. After explicit approval retry with the original proposal, `approved: true` and the returned `approvalId`.",
            "inputSchema": derive_schema,
            "annotations": {
                "title": "Derive Trait",
                "readOnlyHint": false,
                "destructiveHint": true
            }
        },
        {
            "name": "check_traits",
            "description": "Evaluate project files or globs against stored traits in chunks with persistent SQLite caching. Use diffBase (e.g. HEAD) for working-tree changes or staged=true for index contents. Optional include filters narrow either selection. Returns a coverage summary and only the traits and file chunks needing attention. Check summary.status before reporting success. Zero assessments means nothing was reviewed.",
            "inputSchema": check_schema,
            "annotations": {
                "title": "Check Traits",
                "readOnlyHint": true,
                "destructiveHint": false
            }
        }
    ])
}

async fn handle_tool_call(
    state: &McpState,
    approval: &Arc<dyn ApprovalHandler>,
    params: Option<Value>,
) -> Value {
    let Some(params_obj) = params.and_then(|v| v.as_object().cloned()) else {
        return tool_error("missing tools/call parameters");
    };
    let Some(name) = params_obj.get("name").and_then(Value::as_str) else {
        return tool_error("missing tool name in tools/call");
    };
    let args = params_obj
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match name {
        "derive_trait" => {
            let parsed: std::result::Result<DeriveParams, _> = serde_json::from_value(args);
            let derive_params = match parsed {
                Ok(p) => p,
                Err(err) => return tool_error(&format!("invalid derive_trait arguments: {err}")),
            };
            let explicit_root = state.resolve_explicit_root(derive_params.project_root.as_deref());
            if let Some(root) = &explicit_root
                && !root.is_dir()
            {
                return tool_error(&format!(
                    "projectRoot does not exist or is not a directory: {}",
                    root.display()
                ));
            }
            let runtime = match state.resolve_runtime(derive_params.project_root.as_deref(), &[]) {
                Ok(rt) => rt,
                Err(err) => {
                    return tool_error(&format!(
                        "arbitra failed to initialize configuration/models: {err}. Fix arbitra.toml or credentials and retry."
                    ));
                }
            };
            let ctx = DeriveContext {
                store: &runtime.store,
                decision_model: Arc::clone(&runtime.decision_model),
                language_model: Arc::clone(&runtime.language_model),
                approval: Arc::clone(approval),
                pending: &runtime.pending_approval,
                concurrency: runtime.loaded.config.execution.decision_concurrency,
            };
            match derive_trait(&ctx, &derive_params).await {
                Ok(outcome) => tool_ok(&outcome),
                Err(err) => tool_error(&err.to_string()),
            }
        }
        "check_traits" => {
            let parsed: std::result::Result<CheckParams, _> = serde_json::from_value(args);
            let check_params = match parsed {
                Ok(p) => p,
                Err(err) => return tool_error(&format!("invalid check_traits arguments: {err}")),
            };
            let explicit_root = state.resolve_explicit_root(check_params.project_root.as_deref());
            if let Some(root) = &explicit_root
                && !root.is_dir()
            {
                return tool_error(&format!(
                    "projectRoot does not exist or is not a directory: {}",
                    root.display()
                ));
            }
            let runtime = match state
                .resolve_runtime(check_params.project_root.as_deref(), &check_params.include)
            {
                Ok(rt) => rt,
                Err(err) => {
                    return tool_error(&format!(
                        "arbitra failed to initialize configuration/models: {err}. Fix arbitra.toml or credentials and retry."
                    ));
                }
            };
            let check_root = explicit_root
                .as_deref()
                .unwrap_or(runtime.loaded.project_root.as_path());
            let check_cwd = explicit_root.as_deref().unwrap_or(runtime.cwd.as_path());
            if let Err(err) =
                ensure_includes_within_root(check_root, check_cwd, &check_params.include)
            {
                return tool_error(&err.to_string());
            }
            let ctx = CheckContext {
                project_root: check_root,
                cwd: check_cwd,
                excludes: &runtime.loaded.config.excludes,
                exclude_gitignored: runtime.loaded.config.exclude_gitignored,
                execution: &runtime.loaded.config.execution,
                store: &runtime.store,
                cache: &runtime.cache,
                decision_model: Arc::clone(&runtime.decision_model),
                fast_decision_model: runtime.fast_decision_model.clone(),
            };
            match check_traits(&ctx, &check_params).await {
                Ok(report) => tool_ok(&report),
                Err(err) => tool_error(&err.to_string()),
            }
        }
        unknown => tool_error(&format!("unknown tool: {unknown}")),
    }
}

fn tool_ok<T: Serialize>(value: &T) -> Value {
    let structured = serde_json::to_value(value).unwrap_or(Value::Null);
    let text = serde_json::to_string_pretty(&structured).unwrap_or_default();
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": structured,
        "isError": false
    })
}

fn tool_error(message: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    use crate::config::Config;
    use crate::model::{DecisionAnswer, DecisionQuestion};

    struct DummyDecision;
    #[async_trait]
    impl DecisionModel for DummyDecision {
        fn model_id(&self) -> &'static str {
            "dummy"
        }
        async fn decide(
            &self,
            _state: &Value,
            questions: &BTreeMap<String, DecisionQuestion>,
        ) -> Result<BTreeMap<String, DecisionAnswer>> {
            let mut out = BTreeMap::new();
            for (k, q) in questions {
                let choice = if q.criteria.contains_key("atomic") {
                    "atomic"
                } else if q.criteria.contains_key("distinct") {
                    "distinct"
                } else {
                    "compliant"
                };
                out.insert(
                    k.clone(),
                    DecisionAnswer {
                        choice: choice.into(),
                        probabilities: BTreeMap::new(),
                        rationale: None,
                        evidence: None,
                        additional_evidence: Vec::new(),
                        suggestion: None,
                    },
                );
            }
            Ok(out)
        }
    }

    struct DummyLang;
    #[async_trait]
    impl LanguageModel for DummyLang {
        fn model_id(&self) -> &'static str {
            "dummy"
        }
        async fn generate_json(
            &self,
            _s: &str,
            _u: &str,
            _n: &str,
            _schema: &Value,
        ) -> Result<Value> {
            Ok(json!({}))
        }
    }

    fn fixed_state(dir: &TempDir) -> (McpState, TraitStore) {
        let store = TraitStore::new(vec![dir.path().join(".agents/traits")]).unwrap();
        let state = McpState::Fixed(Arc::new(McpRuntime {
            loaded: LoadedConfig {
                project_root: dir.path().to_path_buf(),
                config_path: None,
                config: Config::default(),
                dotenv: BTreeMap::new(),
            },
            cwd: dir.path().to_path_buf(),
            store: store.clone(),
            pending_approval: Mutex::default(),
            cache: EvalCache::in_memory().unwrap(),
            decision_model: Arc::new(DummyDecision),
            fast_decision_model: None,
            language_model: Arc::new(DummyLang),
        }));
        (state, store)
    }

    fn propose_trait_rpc(id: u64) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": "derive_trait",
                "arguments": {
                    "proposedTrait": {
                        "name": "use-case-guards",
                        "subject": "Discriminated union narrowing.",
                        "requirement": "Use generated type guards instead of comparing _tag manually.",
                        "purpose": "Keep union narrowing exhaustive and refactor-safe."
                    }
                }
            }
        })
    }

    #[test]
    fn running_server_reloads_changed_model_settings() {
        let dir = TempDir::new().unwrap();
        let state = McpState::new(dir.path().to_owned(), None);
        let load = |effort: &str| {
            std::fs::write(
                dir.path().join("arbitra.toml"),
                format!("[decision_model]\nprovider = 'codex'\neffort = '{effort}'\n[language_model]\nprovider = 'codex'\n"),
            ).unwrap();
            state.resolve_runtime(None, &[]).unwrap()
        };
        let original = load("low");
        assert!(Arc::ptr_eq(&original, &load("low")));
        let changed = load("high");
        assert_ne!(
            original.decision_model.model_id(),
            changed.decision_model.model_id()
        );
        std::fs::write(dir.path().join(".env"), "ARBITRA_RELOAD_TEST=1\n").unwrap();
        let reloaded_env = state.resolve_runtime(None, &[]).unwrap();
        assert!(!Arc::ptr_eq(&changed, &reloaded_env));
        assert_eq!(
            reloaded_env
                .loaded
                .dotenv
                .get("ARBITRA_RELOAD_TEST")
                .map(String::as_str),
            Some("1")
        );
        std::fs::write(dir.path().join("arbitra.toml"), "[").unwrap();
        assert!(state.resolve_runtime(None, &[]).is_err());
    }

    #[tokio::test]
    async fn mcp_check_traits_rejects_paths_escaping_project_root() {
        use std::fmt::Write as _;

        let parent = TempDir::new().unwrap();
        let repo = parent.path().join("repo");
        let outside = parent.path().join("outside");
        std::fs::create_dir_all(repo.join(".agents/traits")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let secret = outside.join("secret.ts");
        std::fs::write(&secret, "export const secret = 1;\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&secret, repo.join("leak.ts")).unwrap();

        let store = TraitStore::new(vec![repo.join(".agents/traits")]).unwrap();
        let state = McpState::Fixed(Arc::new(McpRuntime {
            loaded: LoadedConfig {
                project_root: std::fs::canonicalize(&repo).unwrap(),
                config_path: None,
                config: Config::default(),
                dotenv: BTreeMap::new(),
            },
            cwd: std::fs::canonicalize(&repo).unwrap(),
            store,
            pending_approval: Mutex::default(),
            cache: EvalCache::in_memory().unwrap(),
            decision_model: Arc::new(DummyDecision),
            fast_decision_model: None,
            language_model: Arc::new(DummyLang),
        }));

        let mut cases = vec![
            "../outside/secret.ts".to_string(),
            secret.to_string_lossy().into_owned(),
            "../outside/*.ts".to_string(),
            "{../outside,src}/*.ts".to_string(),
        ];
        #[cfg(unix)]
        cases.push("leak.ts".to_string());

        let mut input = String::new();
        for (idx, path) in cases.iter().enumerate() {
            let _ = writeln!(
                input,
                "{}",
                json!({
                    "jsonrpc": "2.0",
                    "id": idx + 1,
                    "method": "tools/call",
                    "params": {
                        "name": "check_traits",
                        "arguments": { "include": [path] }
                    }
                })
            );
        }

        let mut output = Vec::new();
        serve_io(state, input.as_bytes(), &mut output)
            .await
            .unwrap();
        let lines: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), cases.len());
        for resp in lines {
            assert_eq!(resp["result"]["isError"], true);
            assert!(
                resp["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("resolves outside project root")
            );
        }
    }

    #[tokio::test]
    async fn mcp_check_traits_enforces_explicit_project_root_even_with_parent_config() {
        use std::fmt::Write as _;

        let parent = TempDir::new().unwrap();
        let repo_a = parent.path().join("repo-a");
        let repo_b = parent.path().join("repo-b");
        std::fs::create_dir_all(parent.path().join(".agents/traits")).unwrap();
        std::fs::create_dir_all(repo_a.join(".git")).unwrap();
        std::fs::create_dir_all(repo_b.join(".git")).unwrap();
        std::fs::write(
            parent.path().join("arbitra.toml"),
            "[decision_model]\nprovider = \"codex\"\n[language_model]\nprovider = \"codex\"\n",
        )
        .unwrap();
        std::fs::write(
            parent.path().join(".agents/traits/no-eval.md"),
            "---\nname: no-eval\nsubject: Code\nrequirement: Avoid eval.\npurpose: Safety\n---\n",
        )
        .unwrap();
        let app_a = repo_a.join("app.ts");
        let secret_b = repo_b.join("secret.ts");
        std::fs::write(&app_a, "export const ok = 1;\n").unwrap();
        std::fs::write(&secret_b, "export const secret = 2;\n").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret_b, repo_a.join("leak.ts")).unwrap();
            std::os::unix::fs::symlink(&repo_b, repo_a.join("leak-dir")).unwrap();
        }

        let state = McpState::new(parent.path().to_path_buf(), None);
        let repo_a_str = repo_a.to_string_lossy().into_owned();
        let mut cases = vec![
            "../repo-b/secret.ts".to_string(),
            secret_b.to_string_lossy().into_owned(),
            "../repo-b/*.ts".to_string(),
        ];
        #[cfg(unix)]
        {
            cases.push("leak.ts".to_string());
            cases.push("leak-dir/*.ts".to_string());
        }

        let mut input = String::new();
        for (idx, path) in cases.iter().enumerate() {
            let _ = writeln!(
                input,
                "{}",
                json!({
                    "jsonrpc": "2.0",
                    "id": idx + 1,
                    "method": "tools/call",
                    "params": {
                        "name": "check_traits",
                        "arguments": {
                            "projectRoot": repo_a_str,
                            "include": [path]
                        }
                    }
                })
            );
        }

        let mut output = Vec::new();
        serve_io(state, input.as_bytes(), &mut output)
            .await
            .unwrap();
        let lines: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), cases.len());
        for resp in lines {
            assert_eq!(resp["result"]["isError"], true);
            assert!(
                resp["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("resolves outside project root")
            );
        }

        // Valid files inside the explicit projectRoot still evaluate when config lives in parent.
        let store = TraitStore::new(vec![parent.path().join(".agents/traits")]).unwrap();
        let fixed = McpState::Fixed(Arc::new(McpRuntime {
            loaded: LoadedConfig {
                project_root: std::fs::canonicalize(parent.path()).unwrap(),
                config_path: Some(parent.path().join("arbitra.toml")),
                config: Config::default(),
                dotenv: BTreeMap::new(),
            },
            cwd: std::fs::canonicalize(parent.path()).unwrap(),
            store,
            pending_approval: Mutex::default(),
            cache: EvalCache::in_memory().unwrap(),
            decision_model: Arc::new(DummyDecision),
            fast_decision_model: None,
            language_model: Arc::new(DummyLang),
        }));
        let ok_req = format!(
            "{}\n{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "check_traits",
                    "arguments": { "projectRoot": repo_a_str, "include": ["app.ts"] }
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "check_traits",
                    "arguments": { "projectRoot": repo_a_str, "include": ["../repo-b/secret.ts"] }
                }
            })
        );
        let mut ok_out = Vec::new();
        serve_io(fixed, ok_req.as_bytes(), &mut ok_out)
            .await
            .unwrap();
        let ok_lines: Vec<Value> = String::from_utf8(ok_out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(ok_lines.len(), 2);
        let ok_resp = ok_lines.iter().find(|v| v["id"] == 1).unwrap();
        let err_resp = ok_lines.iter().find(|v| v["id"] == 2).unwrap();
        assert_eq!(ok_resp["result"]["isError"], false);
        assert_eq!(
            ok_resp["result"]["structuredContent"]["summary"]["status"],
            "clean"
        );
        assert_eq!(
            ok_resp["result"]["structuredContent"]["summary"]["checkedFiles"],
            1
        );
        assert_eq!(err_resp["result"]["isError"], true);
    }

    #[tokio::test]
    async fn mcp_handshake_lists_and_executes_tools() {
        let dir = TempDir::new().unwrap();
        let (state, _) = fixed_state(&dir);

        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-03-26\"}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"check_traits\",\"arguments\":{\"include\":[]}}}\n"
        );

        let mut output = Vec::new();
        serve_io(state, input.as_bytes(), &mut output)
            .await
            .unwrap();

        let text = String::from_utf8(output).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "arbitra");
        assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 2);
        let schema = &lines[1]["result"]["tools"][1]["inputSchema"];
        assert!(schema["properties"]["diffBase"].is_object());
        assert!(schema["properties"]["staged"].is_object());
        assert!(schema["required"].is_null());
        assert_eq!(lines[2]["result"]["isError"], false);
        assert_eq!(lines[2]["result"]["structuredContent"]["files"], json!([]));
        assert_eq!(
            lines[2]["result"]["structuredContent"]["summary"]["status"],
            "no-traits"
        );
    }

    #[tokio::test]
    async fn nested_mcp_exposes_no_tools() {
        let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n";
        let mut output = Vec::new();
        serve_io(McpState::NestedNoOp, input.as_bytes(), &mut output)
            .await
            .unwrap();
        let line: Value = serde_json::from_str(std::str::from_utf8(&output).unwrap()).unwrap();
        assert_eq!(line["result"]["tools"], json!([]));
    }

    #[tokio::test]
    async fn mcp_elicitation_approves_and_creates_trait() {
        let dir = TempDir::new().unwrap();
        let (state, store) = fixed_state(&dir);

        let (mut client_w, server_r) = tokio::io::duplex(8192);
        let (server_w, client_r) = tokio::io::duplex(8192);
        let server_task = tokio::spawn(serve_io(state, server_r, server_w));

        let mut client_lines = BufReader::new(client_r).lines();

        // 1. Initialize advertising MCP 2025-11-25 form elicitation capability.
        let init = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": { "elicitation": { "form": {} } },
                "clientInfo": { "name": "test-client", "version": "1.0" }
            }
        });
        client_w
            .write_all(format!("{init}\n").as_bytes())
            .await
            .unwrap();
        let init_resp: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(init_resp["result"]["protocolVersion"], "2025-11-25");

        // 2. Call derive_trait without `approved`.
        client_w
            .write_all(format!("{}\n", propose_trait_rpc(2)).as_bytes())
            .await
            .unwrap();

        // 3. Server sends `elicitation/create` form request to the client.
        let elicit_req: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(elicit_req["method"], "elicitation/create");
        assert_eq!(elicit_req["params"]["mode"], "form");
        assert_eq!(
            elicit_req["params"]["requestedSchema"]["properties"]["decision"]["enum"],
            json!(["approve", "revise", "skip"])
        );

        // 4. Client approves the form.
        let elicit_resp = json!({
            "jsonrpc": "2.0",
            "id": elicit_req["id"],
            "result": {
                "action": "accept",
                "content": { "decision": "approve" }
            }
        });
        client_w
            .write_all(format!("{elicit_resp}\n").as_bytes())
            .await
            .unwrap();

        // 5. Server finishes tools/call with `Created` and persists the trait!
        let call_resp: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(call_resp["id"], 2);
        assert_eq!(call_resp["result"]["isError"], false);
        assert_eq!(call_resp["result"]["structuredContent"]["_tag"], "Created");
        assert_eq!(store.list().unwrap().len(), 1);
        assert_eq!(store.list().unwrap()[0].name, "use-case-guards");

        drop(client_w);
        server_task.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn mcp_elicitation_handles_revise_decline_and_method_not_found_fallback() {
        let dir = TempDir::new().unwrap();
        let (state, store) = fixed_state(&dir);

        let (mut client_w, server_r) = tokio::io::duplex(8192);
        let (server_w, client_r) = tokio::io::duplex(8192);
        let server_task = tokio::spawn(serve_io(state, server_r, server_w));
        let mut client_lines = BufReader::new(client_r).lines();

        // Initialize with MCP 2025-06-18 `elicitation: {}`.
        let init = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": { "elicitation": {} }
            }
        });
        client_w
            .write_all(format!("{init}\n").as_bytes())
            .await
            .unwrap();
        let _ = client_lines.next_line().await.unwrap().unwrap();

        // Case A: User requests revision with feedback.
        client_w
            .write_all(format!("{}\n", propose_trait_rpc(10)).as_bytes())
            .await
            .unwrap();
        let req_a: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert!(req_a["params"].get("mode").is_none());
        client_w
            .write_all(
                format!(
                    "{}\n",
                    json!({
                        "jsonrpc": "2.0",
                        "id": req_a["id"],
                        "result": {
                            "action": "accept",
                            "content": {
                                "decision": "revise",
                                "feedback": "Limit this rule to src/domain/** files."
                            }
                        }
                    })
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let resp_a: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(
            resp_a["result"]["structuredContent"]["_tag"],
            "RevisionRequired"
        );
        assert_eq!(
            resp_a["result"]["structuredContent"]["feedback"],
            "Limit this rule to src/domain/** files."
        );

        // Case B: User declines the native form.
        client_w
            .write_all(format!("{}\n", propose_trait_rpc(11)).as_bytes())
            .await
            .unwrap();
        let req_b: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        client_w
            .write_all(
                format!(
                    "{}\n",
                    json!({
                        "jsonrpc": "2.0",
                        "id": req_b["id"],
                        "result": { "action": "decline" }
                    })
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let resp_b: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(resp_b["result"]["structuredContent"]["_tag"], "Declined");

        // Case C: Client unexpectedly returns -32601 -> graceful fallback to ApprovalRequired.
        client_w
            .write_all(format!("{}\n", propose_trait_rpc(12)).as_bytes())
            .await
            .unwrap();
        let req_c: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        client_w
            .write_all(
                format!(
                    "{}\n",
                    json!({
                        "jsonrpc": "2.0",
                        "id": req_c["id"],
                        "error": { "code": -32601, "message": "Method not found" }
                    })
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let resp_c: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(
            resp_c["result"]["structuredContent"]["_tag"],
            "ApprovalRequired"
        );

        assert_eq!(store.list().unwrap().len(), 0);

        // Only the exact fallback preview can be committed, without a second elicitation.
        let mut retry = propose_trait_rpc(13);
        retry["params"]["arguments"]["approved"] = json!(true);
        retry["params"]["arguments"]["approvalId"] =
            resp_c["result"]["structuredContent"]["approvalId"].clone();
        client_w
            .write_all(format!("{retry}\n").as_bytes())
            .await
            .unwrap();
        let saved: Value =
            serde_json::from_str(&client_lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(saved["result"]["structuredContent"]["_tag"], "Created");
        assert_eq!(store.list().unwrap().len(), 1);
        drop(client_w);
        server_task.await.unwrap().unwrap();
    }
}
