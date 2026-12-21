---
name: propagate-context-go
subject: Context propagation in Go request handlers, services, and repositories.
requirement: >-
  Propagate the caller's `context.Context` into downstream I/O, RPC, and
  database operations rather than creating `context.Background()` or
  `context.TODO()` inside functions that already receive or should accept a
  request context.
applicability: Non-test Go files handling requests, jobs, or downstream I/O (excludes `main` entrypoints and explicit detached background workers with documented lifecycle).
purpose: Preserve cancellation, deadlines, and distributed tracing across call chains.
paths:
  - "**/*.go"
---

Evaluate only context creation and propagation visible in the file under review.
