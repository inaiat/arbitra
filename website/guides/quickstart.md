# Quickstart

Turn a code-review convention into a version-controlled check in under two minutes. Arbitra ships as a single native Rust binary with built-in support for local SSO coding CLIs (`codex`, `claude`, `agy`), local Ollama, and HTTP decision models.

New to traits? [See how a review comment becomes a check](./why-arbitra.md).

## 1. Install Arbitra

Choose npm or `cargo-binstall` (downloads the prebuilt native binary for your platform in seconds), or compile from source with Rust 1.90+:

```sh
# Via npm (prebuilt native binary)
npm install -g arbitra

# Via cargo-binstall (prebuilt GitHub Release binary)
cargo binstall arbitra

# Or compile from source with Cargo
cargo install --locked arbitra

# Optional: install the bundled agent skills globally via skills.sh
npx skills add inaiat/arbitra
```

Verify the installation:

```sh
arbitra --version
```

## 2. Initialize your repository

Run `arbitra init` at the root of your project:

```sh
arbitra init
# Or generate JSONC / JSON with built-in $schema autocomplete:
# arbitra init --format jsonc
```

This creates:

| Path                                    | Purpose                                                                        |
| --------------------------------------- | ------------------------------------------------------------------------------ |
| `arbitra.toml` (or `.jsonc` / `.json`)  | Provider, exclusion, chunking, cache, and host-allowlist settings with schema  |
| `.agents/traits/`                       | Clean directory for version-controlled Markdown traits only                    |
| `.arbitra/`                             | Auto-gitignored local state directory for SQLite cache, run history, and locks |
| `.agents/skills/arbitra/SKILL.md`       | Proactive preference capture & code review skill for coding agents             |
| `.agents/skills/arbitra-prune/SKILL.md` | Catalog audit, calibration, and pruning skill for growing trait collections    |

With no `arbitra.toml`, Arbitra defaults to the local `codex` CLI (`codex login` SSO, zero API keys). To switch to Claude Code, Antigravity, TypeSafe Jev, Ollama, or an OpenAI-compatible gateway, see [Providers & Security](./providers.md).

## 3. Save your first trait

Create `.agents/traits/use-injected-clock.md` — or copy any of the 10 ready-to-use security, architecture, and language rules from the [Starter Traits Gallery](./starter-traits.md):

```md
---
name: use-injected-clock
subject: Reading the current wall-clock time in application handlers.
requirement: >-
  Read the current time through an injected clock dependency rather than calling
  Date.now(), new Date() with no arguments, or Temporal.Now directly.
applicability: Application routes and domain services.
purpose: Keep time-dependent logic deterministic and fast to test.
paths:
  - src/**/*.ts
---

Prefer passing a `clock: { now(): Date }` parameter or service binding so unit tests
can assert exact timestamps without global monkey-patching.
```

Validate your configuration and traits before running a check:

```sh
arbitra validate
```

## 4. Run your first check

Check matching files directly, or review only your current Git changes:

```sh
# Check explicit paths or globs
arbitra check "src/**/*.ts" --format human

# Review working-tree edits and untracked files against HEAD
arbitra check --diff

# Review staged Git blobs (ideal for pre-commit hooks)
arbitra check --staged --fail-on any

# Render an offline interactive HTML report from SQLite cache (0 model calls)
arbitra report --format html -o reports/arbitra.html
```

Example terminal output when Arbitra verifies two offending branches in one file:

```text
Checked 1 of 1 file(s) with 1 of 1 trait(s), 1 assessment(s).
0 cached, 1 model call(s), 842 ms.
src/routes/readiness.route.ts:25  [VIOLATION 96%]  use-injected-clock
  Calls Temporal.Now directly in the healthy branch instead of using the injected clock.
  > timestamp: Temporal.Now.instant().toString(),
  Suggested change — Replace Temporal.Now.instant() with clock.now().
src/routes/readiness.route.ts:34  [VIOLATION 95%]  use-injected-clock
  Calls Temporal.Now directly in the degraded branch as well.
  > timestamp: Temporal.Now.instant().toString(),
  Suggested change — Replace Temporal.Now.instant() with clock.now().

2 finding(s) across 1 file(s).
```

## 5. Understand coverage status and exit codes

Arbitra never treats an empty check as a passing review. Every JSON, MCP, and SARIF report includes `summary.status`:

| `summary.status`    | CLI exit code                       | Meaning                                                                                   |
| ------------------- | ----------------------------------- | ----------------------------------------------------------------------------------------- |
| `clean`             | `0`                                 | At least one assessment ran and no findings require review                                |
| `findings`          | `1` (or `0` with `--fail-on never`) | At least one `violation` or `inconclusive` assessment needs review                        |
| `no-traits`         | `2`                                 | No traits exist or matched `--traits`                                                     |
| `no-files`          | `2`                                 | No files matched the selection after exclusions and `.gitignore`                          |
| `no-eligible-files` | `2`                                 | Files matched, but all were empty, binary, ignored by directive, or outside trait `paths` |

## Choose your next step

| Goal                                                            | Guide                                         |
| --------------------------------------------------------------- | --------------------------------------------- |
| Copy production-ready rules for security, TS, Rust, Go & Python | [Starter Traits Gallery](./starter-traits.md) |
| Author custom traits, shared layers, and file exceptions        | [Writing Traits](./traits.md)                 |
| Connect `arbitra mcp` to Codex, Claude Code, Cursor, or AGY     | [MCP Server & Agents](./mcp-setup.md)         |
| Run free zero-API-key PR reviews in GitHub Actions with Ollama  | [Git Diffs & CI](./git-workflows.md)          |
| Choose between CLI SSO providers, Ollama, Jev, or HTTP gateways | [Providers & Security](./providers.md)        |
