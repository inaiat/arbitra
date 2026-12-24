# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Arbitra (such as a path traversal outside `projectRoot`, an endpoint allowlist bypass, secret leakage in logs or cache keys, or command injection in a CLI provider), please **do not open a public issue**.

Report it privately via [GitHub Security Advisories](https://github.com/inaiat/arbitra/security/advisories/new) with:

- A clear description of the issue and affected component (`cli`, `mcp`, `config`, `cache`, or `website`).
- Minimal reproduction steps or a proof-of-concept.
- The Arbitra version (`arbitra --version`) and OS.

We aim to acknowledge reports within 72 hours and coordinate a fix before public disclosure.

## Security & Isolation Model

Arbitra is designed to run safely across local multi-repo MCP sessions and CI runners:

- **Zero telemetry:** Arbitra never phones home or sends analytics. Code excerpts go only to the model provider you explicitly configure.
- **Per-project `.env` isolation:** `<project_root>/.env` is parsed into a per-project map without mutating the global process environment, preventing cross-repo credential leaks in shared `arbitra mcp` servers. Process environment variables always take precedence.
- **Outbound host allowlists:** Both `security.allowed_hosts` and `ARBITRA_ALLOWED_HOSTS` are enforced independently before any HTTP provider call.
- **Strict MCP `projectRoot` containment:** When `projectRoot` is set, relative traversals (`../`), external absolute paths, escaping symlinks, and escaping globs are rejected before reading any file.
- **Subprocess sandboxing & anti-recursion:** CLI providers (`codex`, `claude`, `agy`) execute inside ephemeral temporary directories with `ARBITRA_NESTED=1` (which disables nested MCP tools) and without repository write/tool access.
- **CI secret safety:** In GitHub Actions, treat checked-out PR code as untrusted when passing API secrets because the checkout supplies `arbitra.toml` and trait files. Prefer same-repository `pull_request` triggers, exclude untrusted forks, and never use `pull_request_target` with secrets.
- **Local SQLite state:** `.arbitra/cache.sqlite` can store code excerpts and model responses for caching (while `check_history` stores metadata only). Keep `.arbitra/` out of version control.
