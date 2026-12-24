---
name: no-credentials-in-logs
subject: Secret values actually printed by Rust diagnostics.
requirement: >-
  Identify the log, trace or error message first. Flag it only if it prints
  a raw password, token, API key or Authorization value, including via Debug
  of a struct with those fields. Printing request IDs, environment variable
  names or a fixed redaction marker is safe.
applicability: >-
  Production diagnostics. Constructing or sending an HTTP header is not a
  diagnostic, even if the same function also logs a message.
purpose: Keep credentials out of CLI logs and MCP errors.
paths:
  - src/**/*.rs
---

For example, `format!("Bearer {token}")` used for authentication followed by
`eprintln!("Authorization: [REDACTED]")` is safe. Only the literal placeholder
reaches stderr. `eprintln!("Authorization: {header}")` exposes
the header value.
