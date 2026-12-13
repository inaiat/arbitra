# Benchmarks & Validation

Arbitra is validated across three distinct workloads: a **reproducible 100-pair public PR corpus**, a **26-case contextual distant-binding suite**, and a **202-file production TypeScript service** comparing cold and warm cache performance.

## 1. Reproducible 100-pair Python PR benchmark

The repository ships [`scripts/validate-real-pairs.py`](../../scripts/validate-real-pairs.py) to extract 100 real before/after edits (200 total snippets) from three approved public pull requests verified by SHA-256:

| Project                 | PR       | Migration rule                                                                    | Pairs |
| ----------------------- | -------- | --------------------------------------------------------------------------------- | ----- |
| `pytest-dev/pytest`     | `#7852`  | String interpolation (`.format` → f-strings)                                      | 42    |
| `matplotlib/matplotlib` | `#24837` | String interpolation (`.format` → f-strings)                                      | 18    |
| `pandas-dev/pandas`     | `#23592` | Exception assertions (`tm.assert_raises_regex` → `pytest.raises(..., match=...)`) | 40    |

Both sides of every pair are placed in separate files and shuffled strictly by content digest; expected labels are never sent to the model.

### Measured result (same Codex model)

| Metric                          | Arbitra                                     |
| ------------------------------- | ------------------------------------------- |
| Total paired decisions          | `200 / 200` (100 violations, 100 compliant) |
| False positives                 | `0`                                         |
| Missed violations               | `0`                                         |
| Inconclusive                    | `0`                                         |
| Exact verified line matches     | `100 / 100`                                 |
| Model calls (`--batch-size 10`) | `20` (1 call per file)                      |

### Reproduce locally

```sh
# Verify the three public diffs by SHA-256 and list the 200 inputs (0 model calls)
python3 scripts/validate-real-pairs.py > corpus.json

# Run Arbitra through your authenticated Codex CLI
python3 scripts/validate-real-pairs.py --model "$CODEX_MODEL" --arbitra target/release/arbitra > results.json
```

> Methodology note: expected labels are inferred from approved pull requests as a whole rather than independently annotated per snippet. This corpus measures these specific migrations and does not by itself prove accuracy on unrelated languages or rules.

## 2. Distant-context & multi-occurrence suite

To test failure modes common in long files, we evaluated 26 labeled cases (12 violating files with 16 distinct offending locations across TypeScript, JavaScript, Python, Rust, Go, and Java, plus 14 compliant controls including local shadowing):

| Metric                                | Arbitra (with `source.bindings` + multi-evidence) | Baseline (without distant bindings) |
| ------------------------------------- | ------------------------------------------------- | ----------------------------------- |
| Violating files confirmed             | `12 / 12`                                         | `5 / 12`                            |
| Exact offending lines verified        | `16 / 16`                                         | `5 / 16`                            |
| False positives on compliant controls | `0 / 14`                                          | `0 / 14`                            |
| Extra model calls required            | `0`                                               | `0`                                 |

## 3. Production TypeScript monorepo (202 files, 365 assessments)

On a 202-file TypeScript backend service (`11` traits, `365` trait×chunk assessments, identical Codex model):

- **Exact line coverage:** localized all 6 distinct offending occurrences across 3 files (including both healthy and degraded response branches in `readiness.route.ts` lines 25 and 34), with `0` inconclusive assessments and `9 / 9` historical regression controls passed.
- **Warm cache speedup:** **5.6× faster** on repeat runs compared to an uncached baseline, and **0 model calls** after restarting the MCP server thanks to persistent SQLite caching.
