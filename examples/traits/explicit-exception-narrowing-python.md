---
name: explicit-exception-narrowing-python
subject: Exception handling (`except` blocks) in Python code.
requirement: >-
  Catch specific expected exception types and avoid bare `except:` or broad
  `except Exception:` blocks that silently pass or return fallback values
  without logging, re-raising, or translating to a typed domain error.
applicability: Production Python modules (excludes top-level CLI or worker crash boundaries that log and report failures).
purpose: Prevent bugs, typos, and unexpected failures from being silently masked in production.
paths:
  - "**/*.py"
---

Evaluate only exception handlers implemented directly in the file under review.
