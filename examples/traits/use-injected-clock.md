---
name: use-injected-clock
subject: Reading the current wall-clock time in route handlers and application services.
requirement: >-
  Read the current time through an injected clock dependency rather than calling
  Date.now(), new Date() with no arguments, or Temporal.Now directly.
applicability: Production HTTP routes and application services (excludes test fixtures and composition roots).
purpose: Keep time-sensitive handlers deterministic and fast to test without global monkey-patching.
paths:
  - src/routes/**/*.ts
  - src/services/**/*.ts
tier: fast
---

Pass a `clock` dependency (for example `deps.clock.now()`) so unit tests can assert exact timestamps.
