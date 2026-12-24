# Git Diffs & CI

Reviewing only the files touched by a branch or commit keeps feedback fast while preserving full-file accuracy. Arbitra combines Git file selection with chunk-level SQLite caching so unchanged regions cost zero model calls.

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

## Output formats & GitHub Code Scanning (SARIF)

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

### GitHub Actions workflow example

[Arbitra Action](https://github.com/inaiat/arbitra-action) compares the checkout to the PR base commit. Commit your Markdown traits and configure the [TypeSafe provider](./providers.md) for this example. Add `TYPESAFE_API_KEY` as an Actions secret. Only run with credentials on trusted changes, since the checkout controls provider settings and commands.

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
          fail-on: violation
          cache: false
          format: sarif

      - uses: github/codeql-action/upload-sarif@v4
        if: ${{ !cancelled() && steps.review.outputs.report != '' && steps.review.outputs.exit-code != '2' }}
        with:
          sarif_file: ${{ steps.review.outputs.report }}
```

The action uses in-memory SQLite by default. Set `cache: true` on trusted, same-repository PRs to reuse `.arbitra/cache.sqlite` via GitHub Actions. Use the default cache path and a consistent checkout location. The database can include code excerpts, model responses and review history. Keep it out of Git.

A violation fails the check and still produces SARIF. Use `fail-on: never` for advisory findings. Errors and zero assessments still fail. For a plain text review, omit `format: sarif`, the upload step and the `security-events` permission.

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
- Use `--no-cache` on `arbitra check` for an ephemeral in-memory database.
