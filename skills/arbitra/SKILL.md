---
name: arbitra
description: >-
  Use whenever the user corrects an approach, expresses a reusable coding
  preference, approves an alternative idiom, or asks to remember a convention;
  when reconciling conflicting traits; and after generating or editing source
  files or before committing them.
---

# Arbitra

Arbitra captures durable engineering preferences as version-controlled Markdown
traits (`.agents/traits/<name>.md`) and reviews code against them via MCP
(`derive_trait`, `check_traits`) and CLI (`arbitra`). Follow the server's
workflow instructions and each tool's parameter/outcome contract.

## Capture a Preference (`derive_trait`)

Before finishing a response to a correction, reusable coding preference,
approved alternative idiom, or request to remember a convention, evaluate the
**entire exchange across turns** for durable guidance:

- Approving a better idiom or rejecting an unwanted pattern establishes a
  reusable preference even without the words "always", "rule", or "trait".
- **Err on the side of proposing a concise trait.** Skip only clearly one-off
  task decisions, transient facts, or preferences verified as already covered in
  full.
- **Read existing traits before drafting.** Reuse a trait only when its complete
  rule and scope clearly cover the preference. If coverage is uncertain, call
  `derive_trait` with the specific rule or a complete clarification — broad
  related guidance is not a reason to skip; let the tool evaluate overlap and
  reconciliation.
- **Preference capture is a separate responsibility.** Apply and verify the
  requested code changes first, then call `derive_trait` **before your final
  response**. Merely thinking about or mentioning a possible trait is not
  completion.

### Drafting `proposedTrait`

Traits live in `.agents/traits/<name>.md` where the unique kebab-case `name`
(no `trait-` prefix, max 80 chars) is the canonical identity:

- `name`: concise, descriptive kebab-case identifier.
- `subject`: what artifact, call site, or pattern to identify and assess.
- `requirement`: the authoritative, standalone criterion enforced on the subject.
- `applicability` (optional): natural-language scope and exceptions; omit when
  redundant.
- `purpose`: why the preference matters (intent only; never hidden rules).
- `paths` (optional): relative glob patterns (e.g. `["src/**/*.ts"]`) scoping
  which files are evaluated — prefer explicit `paths` so traits stay focused and
  fast.
- `tier` (optional): omit (`default`) for architectural, multi-invariant,
  security, or control-flow rules. Set `fast` **only** for strictly atomic,
  local, single-pattern rules suitable for fast-tier screening in
  `[fast_decision_model]`.
- `context` (optional): concise Markdown examples, counter-examples, or diffs.
  Context clarifies interpretation and must never hide extra obligations.

Keep each trait independently applicable. Clarifications require complete
replacements: omitted optional fields are removed while the existing `name` is
preserved.

### Approval Protocol

1. Always pass `projectRoot` when working in a repository different from the MCP
   server's working directory.
2. Call `derive_trait` **without** `approved: true` first.
   - Clients supporting MCP form elicitation prompt the user natively.
   - On `ApprovalRequired`, show the complete proposed writes and removals and
     offer interactive **Approve / Revise / Skip** choices (plain text only when
     no interactive UI exists).
3. Retry with `approved: true` and the returned `approvalId` **only** for the
   exact unchanged `proposedTrait` and `projectRoot` that the user explicitly
   approved. Permission to edit code is **not** permission to save a trait.
4. On `RevisionRequired`:
   - If actionable feedback was given, revise and call `derive_trait` again.
   - If feedback is empty, ask what to change — never guess or treat Revise as
     Approve. Keep revisions pending across related follow-ups until approved or
     explicitly cancelled.
5. Stop on `Declined`. Never auto-approve writes, silently delete traits, or
   weaken existing traits without explicit user approval.

## Review Code (`check_traits`)

1. After generating or editing source files — and before committing or opening a
   PR — call `check_traits` with `projectRoot`:
   - Prefer `diffBase: "HEAD"` for working-tree edits, `staged: true` for staged
     changes, or an explicit `include` list of changed files.
   - Before commit/PR, omit `traitNames` to review all applicable traits. After
     saving new or updated traits, review the files changed or directly involved
     in the task using those trait names.
   - Whole-repository audits require an explicit request or agreed checkpoint.
2. Always check `summary.status` before reporting results:
   - `clean`: at least one assessment ran and no findings require review.
   - `findings`: inspect each finding using `assessment.evidence` (`status:
     "verified"` gives exact `startLine`–`endLine` and literal `quote`), read the
     surrounding source, confirm applicability, and fix confirmed violations
     with minimal behavior-preserving changes.
   - `no-traits`, `no-files`, `no-eligible-files`: zero assessments ran — never
     report that the code passed review.
3. Re-check corrected files and run relevant project tests/checks until resolved
   — listing findings without fixing confirmed violations is not completion. Ask
   before making behavior-changing or out-of-scope edits.
4. Distinguish between *preference saved*, *changed files reviewed*, and
   *repository audited*. Never claim an automated check passed when findings
   remain or when zero assessments ran.

### File-Scoped Exceptions

Add a leading ignore directive **only** after reading the exact trait, confirming
the exception is genuinely justified, and getting user approval when overriding
their stated preference:

```ts
// arbitra-ignore-file <exact-trait-name>: Concrete reason this rule does not apply.
```

Each directive must appear before the first non-comment code line and include a
non-empty reason (`traits-ignore-file` is also recognized). Never add one just
to silence a finding.

## Failures, Repair, and Catalog Hygiene

- Tool or model errors are incomplete operations — never findings, approvals,
  declines, or clean passes. Report them accurately and keep pending proposals
  intact. Never request API keys or secrets in chat.
- On trait parse errors, ask for consent before editing broken Markdown files,
  preserve all meaningful content, verify with `arbitra validate`, and retry the
  original operation.
- When `.agents/traits/` grows large, noisy, or accumulates `inconclusive`
  assessments, run the **`arbitra-prune`** skill to audit, narrow, consolidate,
  or retire traits safely.

## CLI Reference

- `arbitra init [--format toml|jsonc|json]` — initialize `arbitra.{toml,jsonc,json}`, `.agents/traits/`, `.arbitra/.gitignore`, and bundled skills (`arbitra` + `arbitra-prune`)
- `arbitra validate` — validate `arbitra.{toml,jsonc,json}` (including optional `[fast_decision_model]`), endpoint allowlists, and stored traits
- `arbitra schema` — print the JSON Schema covering `arbitra.toml`, `arbitra.jsonc`, and `arbitra.json`
- `arbitra check <paths/globs>` / `arbitra check --diff` / `arbitra check --staged` — evaluate code (`--format human|json|sarif|html`, `-o <path>`)
- `arbitra report` — render the current report offline from cached SQLite assessments (`--format human|json|sarif|html`, `-o <path>`)
- `arbitra list` — list stored traits across configured layers (tagging `tier: fast` traits)
- `arbitra history` — inspect local review summaries and decisions
- `arbitra cache clear` — clear cached assessments
