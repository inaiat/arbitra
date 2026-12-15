---
name: arbitra-prune
description: >-
  Audit, calibrate, and prune a project's `.agents/traits/` catalog when the
  user asks to review, simplify, clean up, or deduplicate traits, or when a
  catalog grows noisy, redundant, slow, or accumulates `inconclusive` findings.
---

# Arbitra Catalog Audit & Prune

Keep `.agents/traits/` lean, high-signal, and atomic. Every stored trait should
enforce a real, active engineering standard that is neither dead nor redundant
with deterministic linters/typecheckers.

> Ask for every trait: **What real defect or architectural drift slips through
> if this trait is removed or narrowed, and is it worth evaluating on every
> matching chunk?**

## 1. Gather Local Inventory & Telemetry (Zero Model Calls)

Run read-only local commands first — do not trigger model calls until the audit
plan is agreed:

```sh
arbitra validate
arbitra list --json
arbitra report --format json
arbitra history --json --limit 20
```

Read every trait file in `.agents/traits/` (and note any read-only `[shared]`
layers from `trait_dirs`, which must not be modified from a downstream repo).

Build a per-trait snapshot showing:
- **Layer & metadata:** `[repo]` vs `[shared]`, `paths` globs, `tier` (`default` vs `fast`).
- **Reach:** how many files/chunks match `paths` (and whether any glob matches `0` files).
- **Signal:** recent `violation` count, `inconclusive` count, and whether findings are actionable or noisy.

## 2. Evaluate Against the Six Pruning Criteria

Inspect each trait against these objective checks:

1. **Dead or orphaned scope (`Remove` / `Fix paths`):**
   - `paths` matches zero files, references deleted directories/modules, or enforces a framework/pattern no longer present in the repo.
2. **Redundant or overlapping (`Merge` / `Remove`):**
   - Two traits enforce the same requirement on overlapping subjects/paths.
   - Or an existing deterministic tool (`oxlint`, `eslint`, `clippy`, `tsc`, `dependency-cruiser`, `biome`) already enforces the exact rule with 100% precision and zero model cost.
3. **Over-broad scope (`Narrow paths`):**
   - Missing `paths` or overly broad globs (`**/*`) cause a specialized rule (e.g. HTTP routes, DI bootstrap, SQL queries) to run against hundreds of unrelated files.
4. **High `inconclusive` noise (`Calibrate`):**
   - The requirement asks the model to verify facts living in *other* files not visible in the chunk (e.g. internal implementation of an injected service).
   - Fix by tightening `applicability` or adding a brief `context` note clarifying: *"Evaluate only the responsibilities implemented directly in the file under review."*
5. **Compound / non-atomic (`Split`):**
   - One trait bundles 3+ unrelated obligations, hiding subtle breaches or forcing slow models on simple checks.
   - Split into independent atomic traits — keeping complex architectural checks on `default` and optionally marking purely local single-pattern rules `tier: fast`.
6. **Misaligned `tier: fast` (`Adjust tier`):**
   - **Demote from `tier: fast` → `default`** if the rule requires architectural judgment, cross-branch control-flow reasoning, or security/lifecycle invariants (fast classifiers can miss subtle breaches and cause false negatives).
   - **Promote to `tier: fast`** only if the rule is strictly local, single-pattern, and runs across many mostly-clean files where Stage-1 screening saves significant latency.

## 3. Present the Audit Plan & Require Explicit Approval

Never delete, merge, weaken, or silently rewrite traits on your own. Present a
concise decision table to the user first:

| Trait | Files / Chunks | Viol / Inc | Action | Rationale |
| --- | --- | --- | --- | --- |
| `<name>` | `0` | `0 / 0` | `Remove` | Paths match no files since module removal |
| `<name>` | `180` | `1 / 12` | `Calibrate` | Narrow `paths` to `src/routes/**` and scope to local file |
| `<name>` | `55` | `1 / 0` | `Adjust tier` | Architectural port check; remove `tier: fast` to avoid misses |

Wait for explicit user confirmation on which actions to apply.

## 4. Apply Approved Changes & Verify

- Use `derive_trait` (or explicit approved edits to `.agents/traits/<name>.md`)
  and update any `arbitra-ignore-file` / `traits-ignore-file` directives if a
  trait is renamed or removed.
- Never remove a trait merely to silence a legitimate confirmed violation.
- Run verification after applying changes:

```sh
arbitra validate
arbitra report
```

If any traits were narrowed, calibrated, or split, run a targeted check
(`arbitra check <affected-files> --traits <updated-traits>`) to confirm
`inconclusive` noise dropped while true violations remain detected.
