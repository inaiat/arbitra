# arbitra

**Turn code review feedback into reusable engineering standards.**

[![CI](https://github.com/inaiat/arbitra/actions/workflows/ci.yml/badge.svg)](https://github.com/inaiat/arbitra/actions/workflows/ci.yml)
[![npm](https://img.shields.io/npm/v/arbitra)](https://www.npmjs.com/package/arbitra)
[![crates.io](https://img.shields.io/crates/v/arbitra)](https://crates.io/crates/arbitra)
[![License: MIT](https://img.shields.io/badge/license-MIT-amber.svg)](LICENSE)

[Documentation](https://inaiat.github.io/arbitra/) · [Português (Brasil)](https://inaiat.github.io/arbitra/?lang=pt-BR#/docs/why-arbitra) · [Quickstart](https://inaiat.github.io/arbitra/#/docs/quickstart) · [Starter Traits](https://inaiat.github.io/arbitra/#/docs/starter-traits) · [GitHub Action](https://github.com/inaiat/arbitra-action) · [MCP Setup](https://inaiat.github.io/arbitra/#/docs/mcp-setup) · [Benchmarks](https://inaiat.github.io/arbitra/#/docs/benchmarks) · [llms.txt](llms.txt) · [X (@inaiat_dev)](https://x.com/inaiat_dev)

You left the same design comment in three pull requests. Next session, a new teammate — or coding agent — makes the same mistake again.

`arbitra` is a fast, standalone Rust CLI and MCP server that turns recurring engineering feedback into version-controlled Markdown **traits** (`.agents/traits/<name>.md`) and reviews human and AI-generated code against them — locally, via MCP, or in CI — with Tree-sitter context, verified literal line quotes, persistent SQLite caching, zero telemetry, and zero-API-key SSO (`codex`, `claude`, `agy`) or Ollama CI backends.

[Watch the 36-second demo](https://inaiat.github.io/arbitra/#demo) to see how Arbitra catches a password leak in `log.warn({ requestId, ...body })`.

**[Watch the full tutorial on YouTube (2:15)](https://youtu.be/QoJpJY12IzI)** · [Write a trait](https://youtu.be/QoJpJY12IzI?t=15) · [Check the diff](https://youtu.be/QoJpJY12IzI?t=48) · [Run Ollama in GitHub Actions](https://youtu.be/QoJpJY12IzI?t=81)

[![Watch how to turn a PR comment about a leaked password into a CI check with Arbitra and Ollama](website/public/arbitra-tutorial.jpg)](https://youtu.be/QoJpJY12IzI)

## Where Arbitra fits

| Tool | Question | Example |
| --- | --- | --- |
| Linter | Can we decide this from an exact pattern? | Block imports from a specific package. |
| Skill / `AGENTS.md` / `CLAUDE.md` | How should the agent work? | Create the adapter, register it, and run tests. |
| **Arbitra trait** | **Does the design respect our decision?** | **Does `log.warn({ requestId, ...body })` leak a password?** |
| Test | Does the implementation behave correctly? | Can we restore a saved checkpoint? |

Read [Why Arbitra? & FAQ](https://inaiat.github.io/arbitra/#/docs/why-arbitra), or copy any of 10 validated rules from the [Starter Traits Gallery](https://inaiat.github.io/arbitra/#/docs/starter-traits).

![Arbitra workflow: turn a Markdown trait into verified line-by-line review findings](website/public/arbitra-showcase.png)

## Highlights

- **Single native binary** — zero runtime dependencies, works in any repository (TypeScript, Rust, Go, Python, Java, …) with `arbitra.toml`, `arbitra.jsonc`, or `arbitra.json` backed by a published [JSON Schema](https://inaiat.github.io/arbitra/schema.json).
- **Zero-API-key backends** — reuse your local **`codex`**, **`claude`**, or **`agy`** SSO CLI with anti-recursion guards (`ARBITRA_NESTED=1`), or run completely offline on **Ollama** (locally or in GitHub Actions).
- **Verified evidence & Tree-sitter bindings** — resolves distant imports and aliases (`source.bindings`), matches every quoted excerpt verbatim against the reviewed snapshot, and reports exact line ranges (`human`, `json`, `sarif`, and standalone interactive `html`).
- **Persistent SQLite cache** — stores chunk-level decisions in `.arbitra/cache.sqlite` (auto-gitignored) so warm re-runs in MCP or CI finish in milliseconds with `0 model call(s)`.
- **Global multi-repo MCP server** — one `arbitra mcp` registration works across Codex, Claude Code, Antigravity, Cursor, VS Code, Windsurf, and Zed with native approval forms, strict `projectRoot` boundaries, and per-project `.env` isolation ([`server.json`](server.json)).
- **Optional two-stage fast tier** — pair **TypeSafe AI Jev** (`typesafe` / `openrouter-decisions`) for millisecond screening of `tier: fast` traits with automatic Stage-2 verification on `[decision_model]`.

## Quick Start

### Install

```sh
# Via npm (prebuilt native binary for macOS, Linux, and Windows)
npm install -g arbitra

# Via cargo-binstall (prebuilt GitHub Release binary)
cargo binstall arbitra

# Or compile from crates.io (Rust 1.90+)
cargo install --locked arbitra

# Optional: install the bundled agent skills via skills.sh
npx skills add inaiat/arbitra

arbitra --version
```

### Initialize and run

```sh
# 1. Initialize config, .agents/traits/, .arbitra/.gitignore, and bundled skills
arbitra init

# 2. Save a trait (or copy one from the Starter Traits Gallery) and validate
arbitra validate

# 3. Review Git changes or explicit globs
arbitra check --diff
arbitra check --staged --fail-on any
arbitra check "src/**/*.ts" --format human

# 4. Render an interactive HTML report offline from SQLite cache (0 model calls)
arbitra report --format html -o reports/arbitra.html
```

![Arbitra interactive HTML report with KPI summary, trait filters, and verified line quotes](website/public/arbitra-report-preview.png)

## Connect MCP to your coding agent

```sh
# Codex, Antigravity (AGY), or Claude Code
codex mcp add arbitra -- arbitra mcp
agy mcp add arbitra arbitra mcp
claude mcp add arbitra -- arbitra mcp
```

For **Cursor, VS Code, Windsurf, Zed, or Claude Desktop**, add to your MCP JSON config:

```json
{
  "mcpServers": {
    "arbitra": {
      "command": "arbitra",
      "args": ["mcp"]
    }
  }
}
```

See [MCP Server & Coding Agents](https://inaiat.github.io/arbitra/#/docs/mcp-setup) for `derive_trait` approval forms, `check_traits`, `npx` usage, and multi-repo isolation.

## Review pull requests on GitHub (zero API keys)

Use [`inaiat/arbitra-action@v1`](https://github.com/inaiat/arbitra-action) to review every PR with local Ollama on Ubuntu runners — or switch to `provider: project` with SARIF Code Scanning:

```yaml
- uses: actions/checkout@v6
  with:
    fetch-depth: 0
    persist-credentials: false

- uses: inaiat/arbitra-action@v1
  with:
    provider: ollama
    model: qwen3:4b-instruct
    cache: true
    fail-on: violation
```

With `cache: true`, trusted same-repo PRs reuse `.arbitra/cache.sqlite` across runs and **skip Docker completely** on 100% cache hits without committing SQLite to Git. See [Git Diffs & CI](https://inaiat.github.io/arbitra/#/docs/git-workflows) for the full workflow, inputs/outputs, and SARIF upload.

## Trait format

Save one atomic rule per Markdown file in `.agents/traits/<name>.md`, or browse 10 ready-to-copy traits in the [Starter Traits Gallery](https://inaiat.github.io/arbitra/#/docs/starter-traits) ([`examples/traits/`](examples/traits/)):

```markdown
---
name: structured-logs-without-pii
subject: Application logging statements and error telemetry.
requirement: >-
  Do not log raw secrets, authorization headers, API keys, passwords, or
  sensitive personal identifiers. Log safe correlation IDs and redacted
  metadata instead.
purpose: Prevent accidental credential or PII leakage into log aggregators.
paths:
  - src/**
---
```

File-scoped exceptions (leading comment lines only, with a concrete reason):

```ts
// arbitra-ignore-file structured-logs-without-pii: Synthetic test fixture with fake tokens.
```

## Documentation & Benchmarks

| Guide | Covers |
| --- | --- |
| [Why Arbitra? & FAQ](https://inaiat.github.io/arbitra/#/docs/why-arbitra) | Linters vs skills vs traits, monorepos, and common questions |
| [Quickstart](https://inaiat.github.io/arbitra/#/docs/quickstart) | 2-minute setup, coverage statuses, and exit codes (`0` / `1` / `2`) |
| [Writing Traits](https://inaiat.github.io/arbitra/#/docs/traits) | Frontmatter schema, shared `trait_dirs` layers, and ignore directives |
| [Starter Traits Gallery](https://inaiat.github.io/arbitra/#/docs/starter-traits) | 10 validated traits for security, architecture, TS, Rust, Go & Python |
| [Git Diffs & CI](https://inaiat.github.io/arbitra/#/docs/git-workflows) | `--diff`, `--staged`, `arbitra-action@v1`, SARIF 2.1.0, and HTML reports |
| [Configuration](https://inaiat.github.io/arbitra/#/docs/configuration) | `arbitra.toml` / `.jsonc` / `.json`, provider defaults, and env vars |
| [Providers & Security](https://inaiat.github.io/arbitra/#/docs/providers) | SSO CLIs, Ollama tuning, TypeSafe Jev, `.env` isolation, and host allowlists |
| [Detection & Evidence](https://inaiat.github.io/arbitra/#/docs/detection) | Tree-sitter chunking, `source.bindings`, quote verification, and cache keys |
| [Benchmarks & Validation](https://inaiat.github.io/arbitra/#/docs/benchmarks) | Reproducible 100-pair Python PR suite (`scripts/validate-real-pairs.py`), 12/12 distant context, 5.6× cache speedup |
| [CLI Reference](https://inaiat.github.io/arbitra/#/docs/cli) | All subcommands, flags, exit codes, and `RUST_LOG` diagnostics |

## Contributing & Security

See [CONTRIBUTING.md](CONTRIBUTING.md) for local Rust, npm packaging, and [Vite+](https://viteplus.dev) docs development instructions, and [SECURITY.md](SECURITY.md) for Arbitra's isolation model and vulnerability disclosure policy.

## License

[MIT](LICENSE)
