---
name: parameterized-sql-queries
subject: SQL query construction and execution.
requirement: >-
  Pass runtime values to SQL queries via bound parameters or parameterized query
  builders rather than string interpolation, concatenation, or format strings.
applicability: Production database queries and repository implementations.
purpose: Prevent SQL injection vulnerabilities and allow database query plan caching.
paths:
  - src/**
---

Static table or column identifiers selected from a fixed allowlist are acceptable when runtime user values remain parameterized.
