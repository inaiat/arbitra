# CLI Reference

```sh
arbitra [--config <PATH>] <COMMAND>
```

The global `--config <PATH>` option points to an explicit `arbitra.toml`, `arbitra.jsonc`, or `arbitra.json`. When omitted, Arbitra discovers the config file upward from the current working directory (falling back to the Git root).

## Subcommands

| Command               | Summary                                                                                                                           |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `arbitra init`        | Initialize `arbitra.{toml,jsonc,json}`, `.agents/traits/`, `.arbitra/.gitignore`, and bundled skills (`arbitra`, `arbitra-prune`) |
| `arbitra mcp`         | Run the bidirectional JSON-RPC 2.0 MCP server over stdio (`derive_trait`, `check_traits`)                                         |
| `arbitra check`       | Evaluate files, globs, Git working-tree diffs, or staged blobs against stored traits                                              |
| `arbitra report`      | Render the current report directly from cached SQLite assessments without calling any model                                       |
| `arbitra list`        | List effective stored traits across all configured `trait_dirs` layers (marking `tier: fast` traits)                              |
| `arbitra validate`    | Validate `arbitra.{toml,jsonc,json}` (including `[fast_decision_model]`), host allowlists, `.env`, and every trait file           |
| `arbitra schema`      | Print the canonical JSON Schema (Draft 2020-12) covering `arbitra.toml`, `arbitra.jsonc`, and `arbitra.json`                      |
| `arbitra history`     | Inspect or clear recent local review summaries and per-file decisions                                                             |
| `arbitra cache clear` | Delete all cached evaluation assessments from SQLite                                                                              |

## `arbitra check` options

| Flag                     | Default                                | Description                                                                                |
| ------------------------ | -------------------------------------- | ------------------------------------------------------------------------------------------ |
| `<INCLUDE>...`           | required unless `--diff` or `--staged` | File paths or glob patterns to evaluate (also narrows `--diff` / `--staged` selections)    |
| `--diff[=BASE]`          | `HEAD` when flag present               | Review working-tree changes and untracked files against `BASE` (conflicts with `--staged`) |
| `--staged`               | `false`                                | Review staged Git index blob contents, excluding unstaged working-tree edits               |
| `--traits <LIST>`        | all stored traits                      | Comma-separated subset of trait names to evaluate                                          |
| `--circumstances <TEXT>` | none                                   | Optional assessment context passed to the decision model                                   |
| `--format <FMT>`         | `human`                                | Output format: `human`, `json`, `sarif`, or `html`                                         |
| `-o`, `--output <PATH>`  | stdout                                 | Write the formatted report to a file (creating parent directories as needed)               |
| `--fail-on <LEVEL>`      | `violation`                            | Non-zero exit threshold: `violation`, `any` (violation + inconclusive), or `never`         |
| `--no-cache`             | `false`                                | Use an ephemeral in-memory SQLite database instead of the persistent cache file            |
| `-q`, `--quiet`          | `false`                                | Suppress live progress output on `stderr`                                                  |
| `-v`, `--verbose`        | `false`                                | Log every completed model batch on `stderr` (conflicts with `--quiet`)                     |

### Exit codes

- `0` — At least one assessment ran and findings stayed below `--fail-on`.
- `1` — Findings met or exceeded `--fail-on`.
- `2` — Zero assessments ran (`no-traits`, `no-files`, `no-eligible-files`) or an execution/configuration error occurred.

## Other subcommand flags

| Command & Flag                | Default      | Description                                                                                                        |
| ----------------------------- | ------------ | ------------------------------------------------------------------------------------------------------------------ |
| `arbitra init --format <FMT>` | `toml`       | Config format to generate: `toml` (`arbitra.toml`), `jsonc` (`arbitra.jsonc`), or `json` (`arbitra.json`)          |
| `arbitra init --force`        | `false`      | Overwrite existing config file, `.arbitra/.gitignore`, and bundled `SKILL.md` files                                |
| `arbitra report [INCLUDE]...` | project root | Render cached findings (`--diff`, `--staged`, `--traits`, `--format`, `-o/--output`, `--fail-on`, default `never`) |
| `arbitra list --json`         | `false`      | Output effective trait documents as JSON                                                                           |
| `arbitra history --limit <N>` | `10`         | Show the latest `N` completed reviews                                                                              |
| `arbitra history --json`      | `false`      | Emit JSON including per-file decisions, line ranges, revisions, and cache usage                                    |
| `arbitra history --clear`     | `false`      | Delete recorded history rows without clearing cached assessments                                                   |
