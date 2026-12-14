# Detection & Evidence

Most LLM code reviewers fail in two predictable ways: they lose track of imports and aliases in long files, and they invent line numbers that don't match the snapshot. Arbitra's evaluation engine addresses both structurally.

## Evaluation pipeline

```mermaid
flowchart LR
  Select["1. Select Files<br/>Paths, globs, diffs & staged blobs"]
  Chunk["2. Tree-sitter Chunks<br/>Disjoint review ranges + overlap"]
  Bind["3. Distant Bindings<br/>Imports & alias chains"]
  Eval["4. Batched Decisions<br/>Bounded concurrency + SQLite cache"]
  Verify["5. Verify Evidence<br/>Unique literal quote + line range"]
  Report["6. Report & Cache<br/>CLI · JSON · MCP · SARIF · HTML"]
  Select -->|"UTF-8 snapshots"| Chunk
  Chunk -->|"Referenced names"| Bind
  Bind -->|"Uncached chunks"| Eval
  Eval -->|"Primary + extra quotes"| Verify
  Verify -->|"Verified findings"| Report
```

## Tree-sitter syntax-aware chunking

Long files are split into disjoint review ranges (`reviewStartLine..=reviewEndLine`, default `200` lines) with overlapping read-only neighbor context (`contextBefore` and `contextAfter`, default `12` lines per side).

Arbitra uses Tree-sitter grammars to avoid splitting functions, classes, and statements across chunk boundaries for:

- **TypeScript & TSX** (`.ts`, `.mts`, `.cts`, `.tsx`)
- **JavaScript & JSX** (`.js`, `.jsx`, `.mjs`, `.cjs`)
- **Python** (`.py`, `.pyi`)
- **Rust** (`.rs`)
- **Go** (`.go`)
- **Java** (`.java`)

Other file types and oversized constructs fall back cleanly to line- and byte-budget boundaries. Every line belongs to exactly one review range, and a short tail folds into the previous chunk when it already fits in its trailing context.

## Distant imports & alias resolution (`source.bindings`)

In a 300-line file, a call to `emit('ready')` on line 250 may violate a rule only because line 2 imported `send as dispatch` and line 3 assigned `const emit = dispatch`.

For supported languages, Arbitra parses top-level imports and single-line module assignments, matches identifiers referenced in the review range, and walks backward to pull in transitive alias chains into `source.bindings` (within the remaining byte budget, up to 3 KiB and `context_lines` lines):

- **Go grouped & unaliased imports:** handles single imports (`import "fmt"`, `import "example.com/events/v2"`, `import "gopkg.in/yaml.v3"`) and grouped `import ( ... )` blocks, emitting only the referenced specs.
- **No false import propagation:** imports record zero transitive dependencies, so selecting `import "net/http"` never falsely pulls in `import "net"` or evicts actually used imports.
- **Assignment RHS tracking:** module-level aliases follow right-hand-side identifiers only (ignoring string literals and property/field names).
- **Cache-aware:** any change to an adjacent context line or a supplied declaration in `source.bindings` automatically invalidates the affected chunk's cache key.

Setting `execution.context_lines = 0` disables both neighboring context and `source.bindings`.

## Exact evidence verification & multi-branch findings

Structured models return a primary literal excerpt (`evidence`), an optional behavior-preserving `suggestion`, and any additional independent offending excerpts (`additionalEvidence`).

Arbitra verifies every quote against the exact assessed source snapshot:

| `evidence.status` | Meaning                                                           | Reported location                                               |
| ----------------- | ----------------------------------------------------------------- | --------------------------------------------------------------- |
| `verified`        | Literal quote matches **uniquely** in the assessed range          | Exact inclusive `startLine` and `endLine` (plus SARIF `region`) |
| `ambiguous`       | Quote appears more than once (including mixed LF/CRLF duplicates) | Chunk-level in CLI/JSON; file-level in SARIF                    |
| `unmatched`       | Quote not found in the reviewed snapshot                          | Chunk-level in CLI/JSON; file-level in SARIF                    |
| `unavailable`     | Provider returned no quote (e.g. classification-only model)       | Chunk-level in CLI/JSON; file-level in SARIF                    |

### Key verification rules

- **Multiple independent violations in one chunk:** two offending branches (for example, `Temporal.Now` in both healthy and degraded paths) expand into two distinct findings with verified line spans, even on cache hits.
- **Joint multi-line breaches stay grouped:** several statements that jointly cause one breach (such as a missing cleanup/guard) are quoted together as a single continuous excerpt.
- **Deduplication across overlapping context:** findings are deduplicated per `(traitName, endLine)`, preferring a `violation` over `inconclusive` and then the chunk that owns `endLine`.
- **CRLF and line-break normalization:** when source or quote contains `\r`, Arbitra normalizes `\r\n` → `\n` for uniqueness and line-range calculation so LF quotes match CRLF files accurately while mixed LF/CRLF duplicates are properly flagged as `ambiguous`. Leading/trailing bare line breaks disambiguate uniqueness without shifting `startLine`/`endLine`.

## Two-stage fast-tier routing (`tier: fast`)

When `[fast_decision_model]` is enabled in `arbitra.toml`, traits marked `tier: fast` follow a two-stage pipeline while default traits continue going straight to `[decision_model]`:

1. **Stage 1 (Fast screen):** Runs concurrently under its own `fast_decision_model.concurrency` semaphore. Clean (`compliant` / `not-applicable`) results are persisted to SQLite and finish without touching `[decision_model]`.
2. **Stage 2 (Verification, `verify_findings = true`):** Any fast-tier `violation` or `inconclusive` escalates to `[decision_model]` to confirm the breach, clear false positives, and produce verbatim quotes, line ranges, rationales, and fix suggestions. Both Stage-1 and Stage-2 outcomes are cached so re-runs (including cleared false positives) and offline `arbitra report` require zero model calls.

When `[fast_decision_model]` is omitted, disabled, or missing its HTTP API key, `tier: fast` traits fall back transparently to `[decision_model]`.

## Cache identity (`arbitra-eval-v1`)

Each SQLite cache key hashes:

1. Cache schema version (`arbitra-eval-v1`),
2. Effective model identity (provider, endpoint host/path, model name, strict schema mode, CLI command, reasoning effort — never raw secrets),
3. File path, `start_line`, `review_start`, `review_end`,
4. Trait SHA-256 fingerprint (excluding routing metadata `tier`, so adding or removing `tier: fast` never invalidates existing `[decision_model]` cache entries) and optional `circumstances`,
5. Complete chunk text (including context) and every supplied `source.bindings` entry.
