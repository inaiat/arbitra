---
name: colocate-small-domain-errors
subject: Small domain-specific error types.
requirement: >-
  Define small domain-specific error types alongside the domain operations that
  produce them rather than creating standalone error modules, unless separate
  ownership or dependency constraints justify a separate module.
purpose: Keep small error definitions close to their meaning and avoid unnecessary module fragmentation.
paths:
  - src/**
---

Evaluate only the module structure visible in the file under review.
