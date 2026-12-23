---
name: handle-invalid-input
subject: Parsing user input, project files and provider responses in Rust.
requirement: >-
  Return an error or handle a missing value explicitly when input can be
  malformed. Flag an unwrap, expect or panic only when the code shows how
  external input can trigger it.
applicability: Production code. Exclude tests and proven internal invariants.
purpose: Keep invalid input from crashing the CLI or terminating an MCP session.
paths:
  - src/**/*.rs
---
