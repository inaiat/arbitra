# Configuration (`arbitra.toml` / `arbitra.jsonc` / `arbitra.json`)

Arbitra supports **TOML** (`arbitra.toml`), **JSONC** (`arbitra.jsonc`, with comments and trailing commas), and strict **JSON** (`arbitra.json`) backed by a single **JSON Schema** (`https://inaiat.github.io/arbitra/schema.json`, also bundled at `node_modules/arbitra/schema.json` and printable via `arbitra schema`).

Arbitra discovers your configuration file by walking upward from the working directory (falling back to the Git root when none exists). Keep only one config file per directory — if multiple formats coexist in the same folder, Arbitra fails fast with an explicit error. Unknown keys are rejected (except `"$schema"` at the root) to catch typos early.

Partial configs inherit all omitted defaults cleanly — overriding `excludes` alone keeps `codex` as the default provider. Long-lived `arbitra mcp` servers detect edits to both your config file and `.env` and reload automatically on the next request.

## Monorepo

Run `arbitra init` once at the root. The CLI uses the nearest configuration it finds walking up from the working directory. A package-level configuration takes precedence for commands started there. The two configurations do not merge. Use `--config` to select the root configuration explicitly.

| Path at the root        | Contents                                 | Sharing         |
| ----------------------- | ---------------------------------------- | --------------- |
| `arbitra.toml`          | Providers and execution settings         | Commit to Git   |
| `.agents/traits/`       | Shared and package-specific rules        | Commit to Git   |
| `.arbitra/cache.sqlite` | Cached assessments and local run history | Keep out of Git |

Replace the `paths` field in the [domain ports trait](./why-arbitra.md) with this pattern to cover `packages/api`, `packages/worker` and any other package with the same layout.

```yaml
paths:
  - packages/*/src/domain/**/*.ts
```

To restrict the rule to the API, use `packages/api/src/domain/**/*.ts`. Run these commands from the root.

```sh
arbitra validate
arbitra check "packages/*/src/**/*.ts"
arbitra history --limit 5
```

For MCP, set `projectRoot` to the absolute path of the monorepo root and select packages with `include`. This keeps trait paths relative to the monorepo.

Each checkout has its own local database by default. The `eval_cache` table can contain source quotes, rationales and suggestions. The `check_history` table stores summaries and metadata. A new clone or a clean CI runner starts without those assessments. See [how Arbitra matches cached results](./detection.md#cache-identity-arbitra-eval-v1).

## Complete examples

### TOML (`arbitra.toml`)

```toml
#:schema https://inaiat.github.io/arbitra/schema.json
trait_dirs = [".agents/traits"]
excludes = ["**/dist/**", "**/target/**", "**/coverage/**", "**/node_modules/**", "**/.arbitra/**"]
exclude_gitignored = true

[execution]
decision_concurrency = 4
max_traits_per_batch = 16
max_batch_bytes = 24000
chunk_lines = 200
context_lines = 12
history_limit = 100
cache_path = ".arbitra/cache.sqlite"

[decision_model]
provider = "codex"
# model = "gpt-5.4-mini"
# effort = "low"

# Optional two-stage fast tier for atomic traits marked `tier: fast`:
# [fast_decision_model]
# enabled = true
# provider = "openrouter-decisions"
# model = "~typesafe/jev-latest"
# api_key_env = "OPENROUTER_API_KEY"
# concurrency = 16
# verify_findings = true

[language_model]
provider = "codex"

[security]
allowed_hosts = []
```

### JSONC (`arbitra.jsonc`) or JSON (`arbitra.json`)

Generate with `arbitra init --format jsonc` (or `--format json`):

```json
{
  "$schema": "https://inaiat.github.io/arbitra/schema.json",
  "trait_dirs": [".agents/traits"],
  "decision_model": { "provider": "codex", "effort": "low" },
  "language_model": { "provider": "codex" }
}
```

> [!TIP]
> For offline or air-gapped Node/TypeScript repositories, point `"$schema"` to `"./node_modules/arbitra/schema.json"`.

## Top-level keys

| Key                  | Type       | Default                                                  | Description                                                                                                     |
| -------------------- | ---------- | -------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `$schema`            | `string`   | none                                                     | Optional JSON Schema URI for editor autocomplete and validation in `arbitra.json` / `arbitra.jsonc`             |
| `trait_dirs`         | `string[]` | `[".agents/traits"]`                                     | Ordered trait directories; later entries override earlier ones by name and the last entry is writable           |
| `excludes`           | `string[]` | `dist`, `target`, `coverage`, `node_modules`, `.arbitra` | Additional glob patterns always excluded from checks (`.git`, `.worktrees`, and `.arbitra` are always excluded) |
| `exclude_gitignored` | `boolean`  | `true`                                                   | Skip untracked gitignored files while still recovering tracked files via `git ls-files`                         |

## `[execution]`

| Key                              | Type      | Default                 | Description                                                                                                                                 |
| -------------------------------- | --------- | ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `execution.decision_concurrency` | `integer` | `4`                     | Max concurrent decision-model batch requests (`>= 1`)                                                                                       |
| `execution.max_traits_per_batch` | `integer` | `16`                    | Max uncached traits grouped into a single model call per chunk (`>= 1`; set `1` for small local Ollama models)                              |
| `execution.max_batch_bytes`      | `integer` | `24000`                 | Byte budget for serialized chunk payload + trait questions (`>= 1024`)                                                                      |
| `execution.chunk_lines`          | `integer` | `200`                   | Target review lines per chunk before Tree-sitter boundary alignment (`>= 1`)                                                                |
| `execution.context_lines`        | `integer` | `12`                    | Neighboring lines per side (`contextBefore`/`contextAfter`) and line cap for distant `source.bindings` (`0` disables both)                  |
| `execution.history_limit`        | `integer` | `100`                   | Max completed reviews retained in `check_history` (`0` disables history recording)                                                          |
| `execution.cache_path`           | `string`  | `.arbitra/cache.sqlite` | SQLite file path for cached assessments and run history (resolved relative to project root; `.arbitra/` receives an automatic `.gitignore`) |

## `[decision_model]` and `[language_model]`

`decision_model` evaluates code chunks against traits and classifies trait relationships during derivation. `language_model` decomposes compound traits and generates reconciled trait Markdown during `derive_trait`.

| Key                  | Type      | Default          | Description                                                                                                                                          |
| -------------------- | --------- | ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `provider`           | `string`  | `"codex"`        | Decision: `codex`, `agy`, `claude`, `typesafe`, `openrouter-decisions`, `openai-compatible`. Language: `codex`, `agy`, `claude`, `openai-compatible` |
| `base_url`           | `string`  | provider default | HTTP endpoint override (e.g. `http://localhost:11434/v1` or corporate LLM gateway)                                                                   |
| `model`              | `string`  | provider default | Model identifier; optional for CLI providers (`codex`, `agy`, `claude`) to use the CLI default                                                       |
| `api_key_env`        | `string`  | provider default | Name of the environment variable containing the Bearer token (`TYPESAFE_API_KEY`, `OPENROUTER_API_KEY`, etc.)                                        |
| `strict_json_schema` | `boolean` | `true`           | Send strict `json_schema` `response_format` on `openai-compatible` endpoints; set `false` for backends supporting only `json_object`                 |
| `command`            | `string`  | CLI name         | Explicit executable path override for CLI providers (`codex`, `agy`, `claude`)                                                                       |
| `effort`             | `string`  | none             | Optional reasoning effort passed to CLI providers (e.g. `low`, `medium`, `high`)                                                                     |
| `headers`            | `table`   | `{}`             | Extra HTTP headers with `${VAR_NAME}` placeholder expansion from process env or project `.env`                                                       |
| `timeout_secs`       | `integer` | `120`            | Request / subprocess timeout in seconds                                                                                                              |

### Built-in provider defaults

When `base_url`, `model`, or `api_key_env` are omitted, Arbitra applies these defaults:

| Provider                   | Default `base_url` (request path)                         | Default `model`        | Default `api_key_env` (only when `base_url` is unset) |
| -------------------------- | --------------------------------------------------------- | ---------------------- | ----------------------------------------------------- |
| `codex` / `claude` / `agy` | Local CLI (no HTTP)                                       | CLI default            | None (reuses local SSO login)                         |
| `typesafe`                 | `https://api.typesafe.ai/v1` (`POST /v1/systemone`)       | `jev-latest`           | `TYPESAFE_API_KEY`                                    |
| `openrouter-decisions`     | `https://openrouter.ai/api` (`POST /api/alpha/decisions`) | `~typesafe/jev-latest` | `OPENROUTER_API_KEY`                                  |
| `openai-compatible`        | `https://openrouter.ai/api/v1` (`POST /chat/completions`) | `openai/gpt-4.1-mini`  | `OPENROUTER_API_KEY`                                  |

> [!IMPORTANT]
> **Custom `base_url` rule:** Whenever you set a custom `base_url` (such as `https://api.openai.com/v1` or an internal gateway), Arbitra does **not** assume `OPENROUTER_API_KEY` or `TYPESAFE_API_KEY`. Set `api_key_env` explicitly if your endpoint expects a Bearer token, or leave it unset for unauthenticated local servers like Ollama (`http://localhost:11434/v1`).

## `[fast_decision_model]` (optional)

Optional fast-tier decision model used for atomic traits declaring `tier: fast` in YAML frontmatter. When omitted, disabled (`enabled = false`), or missing its HTTP `api_key_env` credential, `tier: fast` traits fall back transparently to `[decision_model]`.

Accepts all `[decision_model]` keys (`provider`, `base_url`, `model`, `api_key_env`, `strict_json_schema`, `command`, `effort`, `headers`, `timeout_secs`) plus:

| Key                                   | Type      | Default                          | Description                                                                                                                                      |
| ------------------------------------- | --------- | -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `fast_decision_model.enabled`         | `boolean` | `true`                           | Toggle the fast tier without removing its provider settings                                                                                      |
| `fast_decision_model.provider`        | `string`  | `"openrouter-decisions"`         | Fast classifier provider (`openrouter-decisions`, `typesafe`, `openai-compatible`, `codex`, `claude`, `agy`)                                     |
| `fast_decision_model.concurrency`     | `integer` | `execution.decision_concurrency` | Independent max concurrent fast-tier batch requests (`>= 1`)                                                                                     |
| `fast_decision_model.verify_findings` | `boolean` | `true`                           | Confirm every fast-tier `violation`/`inconclusive` with `[decision_model]` to eliminate false positives and attach verbatim quotes & suggestions |

## `[security]`

| Key                      | Type       | Default | Description                                                                                                                  |
| ------------------------ | ---------- | ------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `security.allowed_hosts` | `string[]` | `[]`    | Allowed hostnames or wildcard patterns (`*.corp.local`) for HTTP model endpoints; enforced alongside `ARBITRA_ALLOWED_HOSTS` |

## Environment variables

| Variable                | Scope                         | Description                                                                                                         |
| ----------------------- | ----------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `ARBITRA_ALLOWED_HOSTS` | Process env or project `.env` | Comma-separated host allowlist (e.g. `llm.internal,*.corp.local`). Process environment takes precedence over `.env` |
| `ARBITRA_NESTED`        | Internal subprocess guard     | Set to `1` when spawning child CLI providers to disable nested MCP tools and prevent recursion                      |
| `ARBITRA_BINARY_PATH`   | npm launcher                  | Override path to a locally compiled `arbitra` binary instead of the optional native npm package                     |
| `RUST_LOG`              | CLI / MCP diagnostics         | Tracing filter for `stderr` logs (default `warn`; set `RUST_LOG=arbitra=debug` to trace provider calls and routing) |
