---
name: arbitra
description: Use when the user corrects an approach, expresses a reusable coding preference, approves an alternative idiom, or asks to remember a convention; when reconciling conflicting traits; and after generating or editing source files or before committing them.
---

# Arbitra

Arbitra captures durable engineering preferences as version-controlled Markdown traits (`.agents/traits/<name>.md`) and reviews code against them via MCP (`derive_trait`, `check_traits`) and CLI (`arbitra`).

## Capturing and Reconciling Preferences (`derive_trait`)

Use `derive_trait` when the user:
- corrects an implementation choice or architectural pattern,
- expresses a reusable coding preference or convention,
- approves an alternative idiom that should apply going forward, or
- asks to remember a rule or reconcile conflicting traits.

Workflow:
1. Always pass `projectRoot` when working in a repository different from the MCP server's working directory.
2. Call `derive_trait` **without** `approved: true` first.
   - Clients supporting MCP form elicitation prompt the user natively.
   - On `ApprovalRequired`, display the complete proposed writes and removals to the user. Only after explicit approval, retry the exact unchanged proposal with `approved: true` and the returned `approvalId` (including the same `projectRoot`).
   - On `RevisionRequired`, revise the proposal using the returned feedback (or ask the user what to change) before retrying.
3. Never auto-approve trait writes or weaken existing traits without explicit user approval.

## Reviewing Code (`check_traits`)

Use `check_traits` after generating or editing source files and before committing:
- Pass `projectRoot` for the target repository.
- Prefer `diffBase: "HEAD"` for working-tree edits, `staged: true` for staged changes, or targeted `include` paths/globs.
- Always check `summary.status` before reporting results:
  - `clean`: at least one assessment ran and no findings require review.
  - `findings`: review each reported finding (using verified line ranges in `assessment.evidence` when available) and fix violations or resolve inconclusive cases.
  - `no-traits`, `no-files`, `no-eligible-files`: zero assessments ran — never report that the code passed review.
- Never silence findings by weakening traits or adding `arbitra-ignore-file` directives without explicit, justified user approval.

## CLI Reference

- `arbitra init` — initialize `arbitra.toml`, `.agents/traits/`, `.arbitra/.gitignore`, and `.agents/skills/arbitra/SKILL.md`
- `arbitra validate` — validate `arbitra.toml` (including optional `[fast_decision_model]`), endpoint allowlists, and stored traits
- `arbitra check <paths/globs>` / `arbitra check --diff` / `arbitra check --staged` — evaluate code (`--format human|json|sarif|html`, `-o <path>`)
- `arbitra report` — render the current report offline from cached SQLite assessments (`--format human|json|sarif|html`, `-o <path>`)
- `arbitra list` — list stored traits across configured layers (tagging `tier: fast` traits)
- `arbitra history` — inspect local review summaries and decisions
- `arbitra cache clear` — clear cached assessments
