# arbitra

**Turn code review feedback into reusable engineering standards.**

[Documentation](https://inaiat.github.io/arbitra/) · [Português (Brasil)](https://inaiat.github.io/arbitra/?lang=pt-BR#/docs/why-arbitra) · [Why Arbitra?](https://inaiat.github.io/arbitra/#/docs/why-arbitra) · [Quickstart](https://inaiat.github.io/arbitra/#/docs/quickstart) · [Starter Traits](examples/README.md) · [Configuration](https://inaiat.github.io/arbitra/#/docs/configuration) · [MCP Setup](https://inaiat.github.io/arbitra/#/docs/mcp-setup) · [Benchmarks](https://inaiat.github.io/arbitra/#/docs/benchmarks) · [llms.txt](llms.txt) · [X (@inaiat_dev)](https://x.com/inaiat_dev)

You left the same design comment in three pull requests. Next session, a new teammate — or coding agent — makes the same mistake again.

`arbitra` is a fast, standalone Rust CLI and MCP server that turns recurring engineering feedback into version-controlled Markdown **traits** (`.agents/traits/<name>.md`) and reviews human and AI-generated code against them — locally, via MCP, or in CI — with Tree-sitter context, verified literal line quotes, persistent SQLite caching, and zero-API-key SSO backends (`codex`, `claude`, `agy`).

[Watch the 36-second demo](https://inaiat.github.io/arbitra/#demo) to see how Arbitra catches a password leak in a login handler.

![Arbitra workflow: turn a Markdown trait into verified line-by-line review findings](website/public/arbitra-showcase.png)

## Where Arbitra fits

| Tool | Question | Example |
| --- | --- | --- |
| Linter | Can we decide this from an exact pattern? | Block imports from a specific package. |
| Skill / `AGENTS.md` / `CLAUDE.md` | How should the agent work? | Create the adapter, register it, and run tests. |
| **Arbitra trait** | **Does the design respect our decision?** | **Does the domain port expose framework details?** |
| Test | Does the implementation behave correctly? | Can we restore a saved checkpoint? |

Read [Why Arbitra?](https://inaiat.github.io/arbitra/#/docs/why-arbitra) for a full walkthrough, or browse 10 ready-to-copy rules in the [Starter Traits Gallery](examples/README.md).

## Highlights

- **Single native binary** — zero runtime dependencies, works in any repository (TypeScript, Rust, Go, Python, …) with declarative `arbitra.toml`, `arbitra.jsonc`, or `arbitra.json` configuration backed by a published JSON Schema (`https://inaiat.github.io/arbitra/schema.json` and `arbitra schema`).
- **Zero-API-key SSO backends** — delegate structured evaluation/reconciliation directly to your authenticated **`codex`** (`codex login`), **`agy`** (`agy login`), or **`claude`** (Claude Code) CLI using native JSON Schema outputs and automatic anti-recursion guards (`ARBITRA_NESTED=1`).
- **Native Decision Models & optional two-stage fast tier** — supports **TypeSafe AI Jev** directly (`provider = "typesafe"` → `api.typesafe.ai/v1/systemone`), `openrouter-decisions` (`~typesafe/jev-latest`), and any `openai-compatible` endpoint (OpenAI, Ollama, vLLM, Gemini, OpenRouter chat, corporate LLM gateways), with custom headers and `security.allowed_hosts` (`ARBITRA_ALLOWED_HOSTS`). Configure `[fast_decision_model]` with `verify_findings = true` to screen atomic `tier: fast` traits in milliseconds and escalate only findings to `[decision_model]` for exact evidence and fix suggestions (falling back gracefully when no fast API key is set).
- **Multi-repo global MCP server with native form elicitation** — supports MCP `elicitation/create` forms (with automatic fallback to `ApprovalRequired` + `RevisionRequired` for clients without elicitation) and `projectRoot` / absolute-path inference so one global MCP entry in Codex, Antigravity, or Claude Code works seamlessly across all your repositories. Ships an official MCP Registry manifest ([`server.json`](server.json)).
- **Compatible trait format** — Markdown files with YAML frontmatter in `.agents/traits/<name>.md` (`name`, `subject`, `requirement`, optional `applicability`, `purpose`, optional `paths`, optional `tier: fast`, and Markdown `context`).
- **CLI for humans & CI** — review files, Git changes or staged content in human-readable text (with clickable `path:line` links), JSON, SARIF 2.1.0, or self-contained interactive HTML (`--format html -o report.html`). Re-render cached findings offline with `arbitra report` and inspect local decisions with `arbitra history`.

## Quick Start

### Install

```sh
# Via npm (downloads the prebuilt native binary for your platform)
npm install -g arbitra
# or as a project devDependency: pnpm add -D arbitra

# Via cargo-binstall (downloads the prebuilt GitHub Release binary)
cargo binstall arbitra

# Or compile from crates.io (Rust 1.90+)
cargo install --locked arbitra

# Install the bundled agent skills (arbitra + arbitra-prune) via skills.sh
npx skills add inaiat/arbitra

arbitra --version
```

### Initialize and run

```sh
# 1. From the project you want to review, initialize the config and trait directory
arbitra init

# 2. Validate config & traits
arbitra validate

# 3. Save a trait such as the example below, then check matching files
arbitra check "src/**/*.ts" --format human
arbitra report --format html -o reports/arbitra.html

# 4. Connect MCP to Codex, Antigravity (AGY), or Claude Code
codex mcp add arbitra -- arbitra mcp
agy mcp add arbitra arbitra mcp
claude mcp add arbitra -- arbitra mcp
```

### Review Git changes

```sh
arbitra check --diff
arbitra check --diff=origin/main "src/**/*.ts" --format sarif
arbitra check --staged --fail-on any
```

`--diff` compares the working tree to `HEAD` or the specified commit. It includes tracked edits and new files subject to Git ignores and configured exclusions. Before the first commit all regular index and eligible untracked files count as new. `--staged` reads the Git blobs selected from the index, so subsequent edits to the working tree do not change the reviewed content. Both use the current project's configuration and traits. Deleted files, symlinks and submodules are skipped.

The selection is incremental by file. Arbitra reviews the entire selected snapshot and reuses matching cached ranges. Positional paths and globs narrow the selection. An empty selection returns `no-files` and exit code 2.

MCP clients can call `check_traits` with `{"diffBase":"HEAD","include":["src/**/*.ts"]}` or `{"staged":true}`. Use one Git mode at a time. Pass `projectRoot` when the server is running outside your project.

### Review pull requests on GitHub

Use [`inaiat/arbitra-action@v1`](https://github.com/inaiat/arbitra-action) to compare a PR with its base commit. Commit your Markdown traits and provider configuration. The action keeps SQLite in memory by default. Enable `cache: true` to reuse assessments across runs of the same trusted PR without committing the database. See the [workflow and SARIF example](https://inaiat.github.io/arbitra/#/docs/git-workflows).

### Understand check results

The CLI, MCP and JSON report how many files and traits were selected and checked. An assessment is one trait applied to one non-empty chunk, including cached results. The `files` and `traits` lists only contain findings and their referenced rules.

| JSON and MCP `summary.status` | Meaning |
| --- | --- |
| `clean` | At least one assessment ran and none needs review. |
| `findings` | At least one violation or inconclusive assessment needs review. |
| `no-traits` | The catalog or the selected set of traits is empty. |
| `no-files` | No files matched the selection after exclusions. |
| `no-eligible-files` | Files matched but all were empty, binary, ignored by directive or outside the trait paths. |

SARIF includes the same summary under `runs[0].properties.arbitra`. The CLI exits with `0` for a completed check below the selected threshold, `1` for findings at or above it, and `2` if no assessments ran or the check failed. `--fail-on never` only changes the findings threshold. A failed MCP call returns `isError: true`.

For long files, Arbitra uses Tree-sitter to keep declarations and statements together where possible in TypeScript/TSX, JavaScript/JSX, Python, Rust, Go and Java. Other files and oversized constructs use line boundaries. The defaults target 200 lines with up to 12 neighboring lines on each side. A short tail can join the preceding range. The byte budget can reduce a window. Set `execution.context_lines = 0` to disable overlap.

Each chunk's `startLine` identifies the beginning of the excerpt including context. The inclusive `reviewStartLine` and `reviewEndLine` delimit the range being reviewed. Providers receive it as `source.text`, alongside separate `contextBefore` and `contextAfter` strings.

For supported languages, `source.bindings` can supply earlier top-level imports and short assignments from the same snapshot. For example, a call to `emit()` on line 250 can be checked against `const emit = console.log` on line 2. Arbitra matches names in the range and follows earlier aliases within the remaining byte budget, up to 3 KiB and `context_lines` extra lines. This is a context hint. Local names can shadow earlier declarations. Setting `context_lines = 0` disables both adjacent context and these hints. A change to either neighbor or a supplied declaration invalidates the affected cache entry.

For an exact location, use `finding.assessment.evidence`. Arbitra reports `status: "verified"` with a literal `quote` and inclusive `startLine` and `endLine` when the quote occurs exactly once in the review range. If a quote includes neighboring lines, it must be unique in the full excerpt. Match the file's `revision` before posting an annotation. This verifies the location of the quote. A reviewer still needs to confirm the violation.

Repeated, missing and unprovided quotes yield `ambiguous`, `unmatched` and `unavailable` respectively. SARIF reports those findings at file level. Providers returning only a classification retain chunk-level reporting.

Structured models can return a primary quote, an optional correction and further quotes in `additionalEvidence` for the same violation. Each additional quote must match uniquely inside the assigned range. The CLI, JSON, MCP and SARIF report one finding per verified ending line for each trait. A violation takes precedence over an inconclusive assessment at the same location. Two offending branches can therefore produce two findings from one assessment, including on a cache hit. History retains one decision per trait and range.

Git ignore rules apply to untracked files. Tracked files remain eligible even if a later `.gitignore` matches them. Arbitra uses `git ls-files` to recover those entries. For repeated glob checks, the MCP process reuses the last full listing when the project root and Git index contents match. It checks the working tree, ignore rules and explicit `excludes` on every run.

### Inspect local review history

```sh
arbitra history --limit 5
arbitra history --json --limit 1
arbitra history --clear
```

The check summary includes `cacheHits`, `modelCalls` (batches), `elapsedMs`, `violations` and `inconclusive`. Counts of findings reflect deduplication. The JSON history includes all decisions, including compliant and not-applicable results, with file paths, revisions, rule names, line ranges and cache usage.

The local SQLite table `check_history` retains the last 100 completed checks with assessments. It omits source, quotes, prompts, circumstances, suggestions and rationales. The separate assessment cache can contain evidence and model responses. By default both live in `.arbitra/cache.sqlite` (with an auto-created `.arbitra/.gitignore` keeping local state out of `.agents/traits/` and version control). No telemetry service receives this history. Your configured provider still receives inputs for uncached assessments.

Set `execution.history_limit = 0` to stop recording. `arbitra history --clear` deletes existing history. `arbitra cache clear` clears cached assessments separately. `check --no-cache` uses an in-memory database for both.

### Approve trait changes

Review the complete proposed writes and removals before approving. Clients without form support receive `ApprovalRequired`. After explicit user approval, send the original `proposedTrait` and `projectRoot` with `approved: true` and the returned `approvalId` in the same session. Each project keeps one pending preview per proposed trait name. You can approve them in any order. Revising or declining a proposal invalidates only its own ID. Each ID works once.

If another writer saves an independent rule, Arbitra checks the new or edited rules against the proposal and its exact replacements before saving. Changes to a target file, conflicting rules and uncertain results require a fresh preview. Arbitra serializes writes to the same directory and replaces files atomically one at a time.

## Trait format

Save this example as `.agents/traits/colocate-small-domain-errors.md`, or copy ready-to-use traits for TypeScript, Rust, Go, Python, and security boundaries from [`examples/README.md`](examples/README.md).

```markdown
---
name: colocate-small-domain-errors
subject: Small domain-specific error types.
requirement: >-
  Define small domain-specific error types alongside the domain operations that
  produce them rather than creating standalone error modules, unless separate
  ownership or dependency constraints justify a separate module.
purpose: Keep small error definitions close to their meaning and avoid unnecessary module fragmentation.
paths:
  - src/**
---
```

File-scoped exceptions (leading comment lines only):

```ts
// arbitra-ignore-file colocate-small-domain-errors: Shared across multiple packages.
// traits-ignore-file colocate-small-domain-errors: Also supported for compatibility.
```

## Configuration (`arbitra.toml` / `arbitra.jsonc` / `arbitra.json`)

Arbitra auto-discovers `arbitra.toml`, `arbitra.jsonc` (comments + trailing commas), or `arbitra.json` — all validated by a single JSON Schema (`https://inaiat.github.io/arbitra/schema.json`, bundled at `node_modules/arbitra/schema.json`, or printed via `arbitra schema`). Unknown keys are rejected to catch typos immediately. Run `arbitra init --format jsonc` to scaffold a JSONC config.

With no configuration file, Arbitra uses the same Codex CLI defaults as `arbitra init`. If you previously relied on the implicit OpenRouter setup, set `provider = "openai-compatible"` in both model sections. Run `arbitra validate` to inspect the effective providers. The MCP server reloads config changes on the next call.

Cache entries distinguish providers, endpoint hosts and paths, model names, structured output mode, CLI commands and reasoning effort. Pin the model to a revision when available. Run `arbitra cache clear` when the provider changes the model behind an unchanged alias or when routing changes only through headers.

See [`arbitra.example.toml`](arbitra.example.toml) for `codex`, `agy`, `claude`, native TypeSafe `jev-latest` (`typesafe`), `openrouter-decisions`, optional two-stage `[fast_decision_model]` routing (`tier: fast` + `verify_findings`), local Ollama, OpenAI-compatible gateways, multi-directory trait layers, and `security.allowed_hosts`.

## Reproduce the paired review benchmark

```sh
python3 scripts/validate-real-pairs.py > corpus.json
python3 scripts/validate-real-pairs.py --model "$CODEX_MODEL" > results.json
```

The first command verifies three public diffs by SHA-256 and lists the selected pairs without model calls. The second uses the installed Arbitra and the authenticated Codex CLI in a temporary project. It consumes model quota. Use `--arbitra target/release/arbitra` to select a build. For offline corpus extraction, pass `--diff-dir` with files named after the PR numbers, such as `7852.diff`.

The sample contains 42 edits from [pytest](https://github.com/pytest-dev/pytest/pull/7852), 18 from [Matplotlib](https://github.com/matplotlib/matplotlib/pull/24837) and 40 from [pandas](https://github.com/pandas-dev/pandas/pull/23592). It covers Python string interpolation and exception assertions. Expected labels are inferred from approved changes. Reviewers approved the PRs as a whole. They did not independently label each snippet.

The default groups ten statements per file and assigns one scoped trait to each statement. Both sides of a pair always go into different files. Use `--batch-size 1` for isolated statements. The report separates false positives, missed violations, inconclusive decisions, applicability and exact-line matches by rule and project. The sample measures these specific migrations. It cannot establish performance on unrelated rules or languages.

## Build npm packages

```sh
cargo build --release --locked
vpx scripts/stage-npm-packages.mjs --current
npm pack ./dist/npm/arbitra ./dist/npm/@inaiat/arbitra-$(vp env exec node -p "process.platform + '-' + process.arch")
```

The release workflow verifies the tag against Cargo and npm versions, builds six native packages, and tests an offline install of the launcher and Linux x64 package. Publishing requires [npm trusted publishing](https://docs.npmjs.com/trusted-publishers/) with permission to publish each package or a valid `NPM_TOKEN` secret. The workflow publishes the launcher last.

## Documentation website

The GitHub Pages documentation site lives in `website/` (built with Vite+ 1.10) and deploys automatically on pushes to `main` via `.github/workflows/docs.yml`.

```sh
vp install
vp run docs:dev
```

## License

MIT
