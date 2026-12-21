# Starter Traits Gallery

`examples/traits/` contains ten ready-to-use Markdown traits covering architecture boundaries, testability, security, and language-specific reliability rules. Every file in [`examples/traits/`](traits/) is a valid Arbitra trait (no non-trait `.md` files inside that directory), so you can either copy individual traits or mount the directory directly as a shared read-only layer.

## Copy a single trait

```sh
mkdir -p .agents/traits
cp examples/traits/domain-language-ports.md .agents/traits/
arbitra validate
arbitra check --diff --fail-on never
```

Start with `--fail-on never` to inspect findings on your repository before making a rule blocking in CI.

## Or mount as a shared layer

```toml
# arbitra.toml
trait_dirs = ["./examples/traits", ".agents/traits"]
```

Later directories override earlier ones by trait `name`, and `derive_trait` always writes only to the last (primary) directory.

## Catalog

| Trait | Focus | Suggested scope | Tier |
| --- | --- | --- | --- |
| [`domain-language-ports.md`](traits/domain-language-ports.md) | Keep framework types out of domain ports | `src/domain/**/*.ts` | `default` |
| [`validate-boundaries-before-domain.md`](traits/validate-boundaries-before-domain.md) | Validate untrusted input at HTTP/API boundaries | `src/routes/**/*.ts`, `src/controllers/**/*.ts` | `default` |
| [`use-injected-clock.md`](traits/use-injected-clock.md) | Read wall-clock time via injected clock for deterministic tests | `src/routes/**/*.ts`, `src/services/**/*.ts` | `fast` |
| [`colocate-small-domain-errors.md`](traits/colocate-small-domain-errors.md) | Colocate small domain errors with their operations | `src/**` | `default` |
| [`explicit-outbound-timeouts.md`](traits/explicit-outbound-timeouts.md) | Require explicit timeouts/deadlines on outbound I/O | `src/**` | `default` |
| [`parameterized-sql-queries.md`](traits/parameterized-sql-queries.md) | Bind SQL parameters instead of interpolating values | `src/**` | `default` |
| [`structured-logs-without-pii.md`](traits/structured-logs-without-pii.md) | Prevent secrets, tokens, and PII in logs | `src/**` | `default` |
| [`no-unwrap-in-production-rust.md`](traits/no-unwrap-in-production-rust.md) | Avoid panicking `.unwrap()`/`.expect()` in non-test Rust code | `src/**/*.rs` | `fast` |
| [`propagate-context-go.md`](traits/propagate-context-go.md) | Propagate caller `context.Context` instead of `context.Background()` | `**/*.go` | `default` |
| [`explicit-exception-narrowing-python.md`](traits/explicit-exception-narrowing-python.md) | Avoid silently swallowing broad exceptions in Python | `**/*.py` | `default` |

> **Tip:** Prefer deterministic linters (`eslint`, `oxlint`, `clippy`, `ruff`, `golangci-lint`) for exact syntactic checks. Use Arbitra traits for design boundaries, architectural contracts, and judgment calls that static AST rules cannot express reliably.
