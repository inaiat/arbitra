# Git Diffs & CI

Reviewing only the files touched by a branch or pull request keeps feedback fast while preserving full-file accuracy. Arbitra combines Git file selection with chunk-level SQLite caching so unchanged regions cost zero model calls.

## Review working-tree changes (`--diff`)

Compare the working tree against `HEAD` (or any commit/branch such as `origin/main`):

```sh
# Changed tracked files + eligible untracked files vs HEAD
arbitra check --diff

# Narrow to specific paths against origin/main
arbitra check --diff=origin/main "src/**/*.ts" --format sarif
```

- Includes added, modified, and type-changed regular files plus untracked files (subject to `.gitignore` and `excludes`).
- Before the first commit on an unborn `HEAD`, all staged index files and eligible untracked files count as new.
- Deleted files, symlinks, and submodules are skipped. Unmerged conflict entries fail fast with a clear error.

## Review staged contents (`--staged`)

Inspect the exact Git index blobs staged for commit, ignoring unstaged working-tree edits:

```sh
arbitra check --staged --fail-on any
```

Because `--staged` reads blobs via `git cat-file blob <oid>`, editing a file after `git add` never alters the snapshot being evaluated. `--staged` and `--diff` are mutually exclusive.

## Git ignore and tracked-file recovery

By default (`exclude_gitignored = true`), untracked files matched by `.gitignore` are skipped while **already-tracked files remain eligible** even if a later `.gitignore` rule matches them. Arbitra consults `git ls-files` to recover those tracked paths and, in long-lived MCP processes, reuses the listing while the Git index digest is unchanged.

## GitHub Actions (`inaiat/arbitra-action@v1`)

Use [Arbitra Action](https://github.com/inaiat/arbitra-action) to review every pull request against its base commit. You can run **completely free with zero API keys** using local Ollama on Ubuntu runners, or use your project's configured cloud/gateway provider with SARIF Code Scanning.

### Option 1: Zero-API-key PR review with local Ollama (recommended for quick CI)

Commit your Markdown rules in `.agents/traits/` and save this 29-line workflow as `.github/workflows/arbitra.yml`:

```yaml
name: Arbitra

on: pull_request

permissions:
  contents: read

jobs:
  review:
    if: github.event.pull_request.head.repo.full_name == github.repository
    runs-on: ubuntu-latest
    timeout-minutes: 20
    steps:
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

How Ollama mode works under the hood:

1. **Checks cache first:** Runs `arbitra report` against the restored PR SQLite cache. If all eligible chunks are already cached, **Docker and Ollama are never started** — warm re-runs finish in seconds (`0 model call(s)`, ~93% faster in CI).
2. **Automatic container lifecycle:** When uncached chunks exist, the action starts a pinned Ollama container on `127.0.0.1:11434`, pulls the requested model (default `qwen3:4b-instruct`), runs the check with a temporary config override, and removes both the container and temp file afterward.
3. **Smart skip on unrelated PRs:** If a PR only touches files outside your trait `paths` (for example `README.md`), Ollama mode succeeds cleanly with `skipped=true` and `exit-code=0`. Missing traits and execution errors still fail.

> [!TIP]
> Start with `fail-on: never` on your first couple of PRs to inspect Qwen's findings in the job summary, then switch to `fail-on: violation` once calibrated. For small 4B–7B local models, setting `execution.max_traits_per_batch = 1` in `arbitra.toml` avoids mixing rules or hitting short output limits.

### Option 2: Project provider + GitHub Code Scanning (SARIF)

The default `provider: project` uses your repository's configured `[decision_model]` (such as [TypeSafe Jev or an OpenAI-compatible gateway](./providers.md)) without Docker. Upload SARIF results to GitHub Code Scanning to surface verified line annotations directly on the PR diff:

```yaml
name: Arbitra

on: pull_request

permissions:
  contents: read
  security-events: write

jobs:
  review:
    if: github.event.pull_request.head.repo.full_name == github.repository && github.actor != 'dependabot[bot]'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v6
        with:
          fetch-depth: 0
          persist-credentials: false

      - uses: inaiat/arbitra-action@v1
        id: review
        env:
          TYPESAFE_API_KEY: ${{ secrets.TYPESAFE_API_KEY }}
        with:
          provider: project
          fail-on: violation
          cache: true
          format: sarif

      - uses: github/codeql-action/upload-sarif@v4
        if: ${{ !cancelled() && steps.review.outputs.report != '' && steps.review.outputs.exit-code != '2' }}
        with:
          sarif_file: ${{ steps.review.outputs.report }}
```

> [!WARNING]
> Only pass API secrets on **trusted changes** (`pull_request` from the same repository, excluding untrusted forks and bots). The checkout supplies trait rules, endpoints, and optional CLI commands. Arbitra Action automatically rejects `pull_request_target`.

### Action inputs & outputs

| Input      | Default                      | Description                                                                                        |
| ---------- | ---------------------------- | -------------------------------------------------------------------------------------------------- |
| `provider` | `project`                    | `project` uses `arbitra.toml`; `ollama` starts a local Docker container on Linux runners           |
| `model`    | `qwen3:4b-instruct` (Ollama) | Local Ollama model name/tag; only valid with `provider: ollama`                                    |
| `fail-on`  | `violation`                  | `violation` fails on violations, `any` also fails on inconclusive, `never` reports without failing |
| `cache`    | `false`                      | Set `true` on trusted same-repo PRs to reuse `.arbitra/cache.sqlite` via GitHub Actions cache      |
| `format`   | `human`                      | Output format: `human`, `json`, `sarif`, or `html`                                                 |
| `base`     | PR base SHA                  | Git revision to compare against (required outside `pull_request` events)                           |
| `version`  | `0.1.9`                      | Exact Arbitra CLI npm version (`x.y.z`) installed with `--ignore-scripts`                          |

| Output      | Description                                                                                          |
| ----------- | ---------------------------------------------------------------------------------------------------- |
| `report`    | Absolute path to the generated report file on the runner (present even when findings fail the check) |
| `exit-code` | `0` passed or skipped, `1` threshold reached, `2` execution error or empty review in `project` mode  |
| `skipped`   | `"true"` when `provider: ollama` found no changed files matching configured trait `paths`            |

## Output formats & interactive HTML reports

Arbitra supports four output formats via `--format` (write to a file with `-o, --output <PATH>`):

| Format  | Best for                                                                                           |
| ------- | -------------------------------------------------------------------------------------------------- |
| `human` | Local terminal reviews with clickable `path:line` links, quoted evidence, rationales & suggestions |
| `json`  | Scripts, custom CI gates, and agent pipelines (`summary`, `traits`, `files`)                       |
| `sarif` | SARIF 2.1.0 for GitHub Code Scanning and IDE problem views                                         |
| `html`  | Self-contained interactive HTML report with severity/trait filters and copyable `path:line` links  |

In SARIF output:

- Verified findings include exact `physicalLocation.region` (`startLine`, `endLine`, `snippet.text`).
- `ambiguous`, `unmatched`, or `unavailable` findings are reported at file level so nothing is silently dropped.
- Every run records `runs[0].properties.arbitra` with the complete coverage summary, and `executionSuccessful` is `false` when zero assessments ran.

### Self-contained HTML report (`--format html`)

Generate a shareable single-file HTML report during `arbitra check` or offline anytime from your SQLite cache using `arbitra report --format html -o reports/arbitra.html` (zero model calls, dark/light toggle, trait & severity filters, copyable `path:line` links):

![Arbitra interactive HTML report with KPI summary, trait filters, and verified line quotes](../public/arbitra-report-preview.png)

## Persistent SQLite cache & local history

Every chunk assessment is cached in `.arbitra/cache.sqlite` (configurable via `execution.cache_path`), keeping `.agents/traits/` dedicated exclusively to version-controlled Markdown traits.

```sh
# Render an offline HTML report directly from cached SQLite results (0 model calls)
arbitra report --format html -o reports/arbitra.html

# Inspect the last 10 completed runs
arbitra history --limit 10

# Inspect per-file decisions as JSON
arbitra history --json --limit 1

# Clear history without clearing cached assessments
arbitra history --clear

# Clear cached assessments separately
arbitra cache clear
```

- `check_history` stores only metadata (`path`, `revision`, `traitName`, review line bounds, `classification`, `cached`, and run `summary`) — never source code, quotes, prompts, or rationales.
- `.arbitra/` automatically receives a self-ignoring `.gitignore` (`*`) when initialized or created; adding `.arbitra/` to your root `.gitignore` is also good practice.
- In CI with `cache: true`, keep the default `execution.cache_path` and a consistent checkout path. Because SQLite can contain code excerpts and model responses, only enable Actions caching when that is acceptable for your repository.
- Use `--no-cache` on `arbitra check` for an ephemeral in-memory database.
