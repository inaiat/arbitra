# Starter Traits Gallery

Ten validated, production-ready Markdown traits covering security boundaries, architectural contracts, and language-specific reliability rules. Every trait below is loaded directly from [`examples/traits/`](../../examples/traits/) and passes `arbitra validate`.

> [!TIP]
> Start by adopting **one** trait that reflects a comment your team already repeats in pull requests. Run `arbitra check --diff --fail-on never` first to calibrate paths and confirm zero false positives before making it blocking in CI.

## Two ways to adopt starter traits

### Copy a single trait

Click **Copy trait** (or **Copy save cmd**) on any card below, save it to `.agents/traits/<name>.md`, and validate:

```sh
arbitra validate
arbitra check --diff --fail-on never
```

### Or mount the gallery as a shared read-only layer

Keep organization-wide rules in a shared directory and override individual traits per repository in `arbitra.toml`:

```toml
trait_dirs = ["./examples/traits", ".agents/traits"]
```

Later entries override earlier ones with the same `name`, and `derive_trait` always writes only to the last directory.

## Browse & copy traits

<!-- STARTER_TRAITS_GALLERY -->

> [!NOTE]
> Prefer deterministic linters (`eslint`, `oxlint`, `clippy`, `ruff`, `golangci-lint`) for exact syntax rules. Reserve Arbitra traits for design boundaries, semantic leaks (like `...body` spreading a password into logs), and architectural invariants that AST rules cannot capture reliably.

[Write a custom trait](./traits.md) · [Run in GitHub Actions](./git-workflows.md) · [Connect MCP](./mcp-setup.md)
