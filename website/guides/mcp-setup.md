# MCP Server & Coding Agents

Register **`arbitra mcp`** once globally and use it across all of your repositories. Arbitra speaks bidirectional JSON-RPC 2.0 over stdio and supports MCP protocol versions `2025-11-25`, `2025-06-18`, `2025-03-26`, and `2024-11-05`.

## Register with your coding agent

### Codex, Antigravity, and Claude Code (CLI)

```sh
# Codex
codex mcp add arbitra -- arbitra mcp

# Antigravity (AGY)
agy mcp add arbitra arbitra mcp

# Claude Code
claude mcp add arbitra -- arbitra mcp
```

### Cursor, VS Code, Windsurf, Zed, and Claude Desktop (JSON)

In any MCP client configured via JSON (such as `.cursor/mcp.json`, `.vscode/mcp.json`, Windsurf, Zed, or `claude_desktop_config.json`), register `arbitra` as a stdio server:

```json
{ "mcpServers": { "arbitra": { "command": "arbitra", "args": ["mcp"] } } }
```

If you prefer not to install `arbitra` globally, use `npx`:

```json
{ "mcpServers": { "arbitra": { "command": "npx", "args": ["-y", "arbitra", "mcp"] } } }
```

### Repository instructions & bundled skills

`arbitra init` writes `.agents/skills/arbitra/SKILL.md` ([Agent Skill (`SKILL.md`)](../../skills/arbitra/SKILL.md)) and `.agents/skills/arbitra-prune/SKILL.md` ([Catalog Audit Skill (`arbitra-prune`)](../../skills/arbitra-prune/SKILL.md)). You can also add a short pointer in `AGENTS.md` or `CLAUDE.md`:

```md
## Arbitra

- Use `derive_trait` whenever a durable coding preference or correction is established.
- After editing source files or before committing, call `check_traits` with `projectRoot` and `diffBase: "HEAD"`.
- Always check `summary.status`; zero assessments means nothing was reviewed.
```

## Exposed MCP tools

### `derive_trait`

Proposes, decomposes, clarifies, or reconciles a reusable coding preference against stored traits.

| Parameter       | Type       | Required | Description                                                                                                               |
| --------------- | ---------- | -------- | ------------------------------------------------------------------------------------------------------------------------- |
| `proposedTrait` | `TraitDoc` | Yes      | Proposed trait object (`name`, `subject`, `requirement`, `purpose`, optional `applicability`, `paths`, `tier`, `context`) |
| `approved`      | `boolean`  | No       | Must be omitted or `false` on the first call; set `true` only after explicit user approval                                |
| `approvalId`    | `string`   | No       | One-time token returned by `ApprovalRequired`; bound to the exact proposal and project                                    |
| `projectRoot`   | `string`   | No       | Target repository root when the global MCP server runs in another directory                                               |

#### Approval & elicitation contract

1. Call `derive_trait` **without** `approved: true` first.
2. Clients advertising MCP form elicitation (`elicitation: { form: {} }` or `elicitation: {}`) prompt the user natively with `approve` / `revise` / `skip` + optional feedback.
3. Clients without form elicitation receive `ApprovalRequired` containing the complete proposed writes, removals, and a one-time `approvalId`. Show the full preview to the user; only after explicit approval, retry the **exact unchanged** `proposedTrait` and `projectRoot` with `approved: true` and `approvalId`.
4. On `RevisionRequired`, incorporate the returned `feedback` (or ask the user) and propose again.
5. Each project retains one pending preview per proposed trait name; revising or declining one proposal never invalidates other pending previews, and concurrent edits to target files invalidate stale previews automatically.

### `check_traits`

Evaluates project files, globs, working-tree diffs, or staged snapshots against stored traits with persistent SQLite caching.

| Parameter       | Type       | Required | Description                                                                               |
| --------------- | ---------- | -------- | ----------------------------------------------------------------------------------------- |
| `include`       | `string[]` | No       | Paths or globs relative to `projectRoot` / cwd, or absolute paths within `projectRoot`    |
| `diffBase`      | `string`   | No       | Review working-tree changes + untracked files relative to this Git commit (e.g. `"HEAD"`) |
| `staged`        | `boolean`  | No       | Review staged Git index blobs only (mutually exclusive with `diffBase`)                   |
| `traitNames`    | `string[]` | No       | Subset of trait names to check; omit for all stored traits, empty array selects none      |
| `circumstances` | `string`   | No       | Optional workflow context; treated as untrusted data and never overrides a trait          |
| `projectRoot`   | `string`   | No       | Target repository root; enforces strict path/symlink/glob containment                     |

## Multi-repo isolation & live reload

A single global `arbitra mcp` process handles multiple repositories safely:

- **Strict `projectRoot` boundary:** when `projectRoot` is supplied, Arbitra validates that it is an existing directory and rejects any relative traversal (`../sibling/secret.ts`), absolute external path, escaping symlink, or escaping glob (`../sibling/*.ts`, `{../sibling,src}/*.ts`) — even if a shared `arbitra.toml` exists in a parent directory.
- **Per-project `.env` isolation:** each repository's `.env` is parsed into its own runtime without mutating global process environment variables.
- **Automatic config reload:** edits to `arbitra.toml` or `.env` are detected on the next tool call and rebuild the runtime cleanly.
- **Anti-recursion guard:** when `ARBITRA_NESTED=1` is set (inside child CLI provider subprocesses), `arbitra mcp` exposes zero tools (`tools/list` returns `[]`).

> [!TIP]
> If an MCP client fails to start `arbitra`, run `arbitra validate` in the target repo first to verify your provider config and binary on `PATH`, or pass the absolute path to the binary in `command`.
