# Contributing to Arbitra

Contributions, bug reports, starter traits, and documentation improvements are welcome.

## Prerequisites

- **Rust 1.90+** (`rustfmt` and `clippy` components) for the CLI and MCP server
- **Node.js 20+** and **[Vite+](https://viteplus.dev)** (`vp`) for the documentation website and npm launcher tests

## Common Development Commands

### Rust CLI & MCP server

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets --locked
```

### Documentation website (`website/`)

```sh
vp install
vp run docs:dev      # local dev server with live content rebuild
vp run test:website  # format check, type-aware lint, production build, and unit tests
```

When editing `website/guides/*.md`, keep the Brazilian Portuguese counterpart in `website/guides/pt-BR/*.md` in sync (especially indexed CLI, configuration, and MCP parameter tables, which are verified by `website/tests/content.test.ts`).

### npm launcher & packaging

```sh
cargo build --release --locked
vpx scripts/stage-npm-packages.mjs --current
vp run test:npm
```

### Starter traits (`examples/traits/`)

New traits in `examples/traits/` must:

1. Be atomic, language-idiomatic, and pass `arbitra validate`.
2. Target semantic or architectural judgment that deterministic linters cannot reliably express.
3. Have a kebab-case `name` matching `<name>.md` and explicit `paths` globs.

## Pull Requests

- Keep PRs focused and include tests for behavior changes.
- Ensure `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets --locked`, and `vp run test:website` pass locally before opening a PR.
- Open an issue or discussion first if you are proposing a new provider backend or breaking config schema change.
