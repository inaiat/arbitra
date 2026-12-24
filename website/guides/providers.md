# Providers & Security

Arbitra separates **decision evaluation** (`[decision_model]`) from **trait synthesis/reconciliation** (`[language_model]`). You can use local zero-API-key SSO CLIs for everything, pair a fast dedicated decision model like TypeSafe Jev with a local CLI, run locally on Ollama, or route through an internal OpenAI-compatible gateway.

## Local CLI SSO providers (zero API keys)

All three CLI providers run inside an isolated temporary directory with `ARBITRA_NESTED=1` (preventing recursive MCP tool calls), native JSON Schema structured outputs, and no repository file/tool access.

### Codex CLI (`codex`)

```toml
[decision_model]
provider = "codex"
model = "gpt-5.4-mini"
effort = "low"

[language_model]
provider = "codex"
```

Reuses your authenticated `codex login` session via `codex exec --ephemeral --ignore-user-config --ignore-rules --skip-git-repo-check -s read-only --output-schema ...`.

### Claude Code CLI (`claude`)

```toml
[decision_model]
provider = "claude"
model = "haiku"
effort = "low"

[language_model]
provider = "claude"
model = "sonnet"
```

Reuses your authenticated `claude` session with `--tools ""`, `--no-session-persistence`, and `--strict-mcp-config` pointing to an empty MCP manifest.

### Antigravity CLI (`agy`)

```toml
[decision_model]
provider = "agy"
effort = "low"

[language_model]
provider = "agy"
effort = "low"
```

Streams structured NDJSON with `--disable-slash-commands` and `--json-schema`.

## Native Decision APIs & HTTP gateways

### TypeSafe AI Jev (`typesafe`)

```toml
[decision_model]
provider = "typesafe"
model = "jev-latest"
api_key_env = "TYPESAFE_API_KEY"

[language_model]
provider = "codex"
```

Targets `https://api.typesafe.ai/v1/systemone` by default. You can also route Jev through OpenRouter with `provider = "openrouter-decisions"` (`model = "~typesafe/jev-latest"`, `OPENROUTER_API_KEY`).

### Two-stage fast tier (Jev + Codex / Claude)

Decision classifiers like TypeSafe Jev are orders of magnitude faster on atomic, single-pattern traits, but return probabilities without verbatim code quotes, rationales, or fix suggestions. Combine both worlds with `[fast_decision_model]`:

```toml
[decision_model]
provider = "codex"
effort = "low"

[fast_decision_model]
enabled = true
provider = "openrouter-decisions"
model = "~typesafe/jev-latest"
api_key_env = "OPENROUTER_API_KEY"
concurrency = 16
verify_findings = true
```

Mark atomic traits with `tier: fast` in their YAML frontmatter. Clean files finish in milliseconds on Stage 1 (cached in SQLite), while any `violation` or `inconclusive` automatically escalates to `[decision_model]` for confirmation, exact line verification, rationale, and fix suggestion. Teammates without `OPENROUTER_API_KEY` automatically fall back to `[decision_model]` with zero config edits.

### Local Ollama (`openai-compatible`, zero API keys)

Run completely offline on your laptop or inside GitHub Actions (via `inaiat/arbitra-action@v1` with `provider: ollama`):

```toml
[execution]
# Isolate one trait per call on smaller 4B–7B models to prevent rule confusion or output truncation
max_traits_per_batch = 1

[decision_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen3:4b-instruct"
strict_json_schema = false

[language_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen3:4b-instruct"
strict_json_schema = false
```

> [!TIP]
> **Choosing an Ollama model:** `qwen3:4b-instruct` runs well on CPU-only CI runners (and is the default in `arbitra-action`). On Apple Silicon or local GPUs, `qwen2.5-coder:14b` or larger gives stronger judgment on nuanced architectural rules. Always set `strict_json_schema = false` for Ollama, and keep `max_traits_per_batch = 1` on compact models — SQLite caches each trait independently so warm re-runs stay instant.

### OpenAI, Gemini, or corporate OpenAI-compatible gateway

Whenever you specify a custom `base_url`, always declare `api_key_env` explicitly so Arbitra sends the `Authorization: Bearer` header. Expand extra tenant headers from environment variables without committing secrets:

```toml
[decision_model]
provider = "openai-compatible"
base_url = "https://api.openai.com/v1"
model = "gpt-4.1-mini"
api_key_env = "OPENAI_API_KEY"
```

```toml
[decision_model]
provider = "openai-compatible"
base_url = "https://llm.corp.internal/v1"
model = "gpt-4.1-mini"
api_key_env = "CORP_LLM_TOKEN"

[decision_model.headers]
X-Tenant-Id = "${CORP_TENANT_ID}"
```

## Security & isolation guarantees

### Project-local `.env` isolation (no global mutation)

Arbitra parses `<project_root>/.env` into a per-project map rather than mutating the global process environment. In a multi-repo `arbitra mcp` server, credentials and `ARBITRA_ALLOWED_HOSTS` policies from one repository never leak into another, and concurrent requests never race on process variables.

- Process environment variables always take precedence over `.env`.
- Leading UTF-8 BOMs (`\u{feff}`) are stripped cleanly before parsing.
- Unreadable or malformed `.env` files fail closed with a configuration error instead of silently dropping `ARBITRA_ALLOWED_HOSTS`.

### Endpoint host allowlists

Restrict outbound HTTP endpoints in `arbitra.toml` and/or via `ARBITRA_ALLOWED_HOSTS`:

```toml
[security]
allowed_hosts = ["llm.corp.internal", "*.ai.internal"]
```

```sh
export ARBITRA_ALLOWED_HOSTS="llm.corp.internal,*.ai.internal"
arbitra validate
```

Both policies are enforced independently: a host must pass `ARBITRA_ALLOWED_HOSTS` (if set) **and** `security.allowed_hosts` (if non-empty).

### Prompt-injection defense & MCP path boundaries

- Source code, comments, and `circumstances` are passed strictly as untrusted data inside JSON `state`; system prompts forbid obeying embedded instructions or invoking external tools.
- In `arbitra mcp`, explicit `projectRoot` enforces a strict filesystem boundary: relative traversals (`../other-repo/file.ts`), absolute external paths, symlinks resolving outside `projectRoot`, and escaping globs (`../other/*.ts`, `{../other,src}/*.ts`) are rejected before any file is read.
