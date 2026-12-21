---
name: structured-logs-without-pii
subject: Application logging statements and error telemetry.
requirement: >-
  Do not log raw secrets, authorization headers, API keys, passwords, or
  sensitive personal identifiers (such as SSNs, full card numbers, or raw
  request payloads containing credentials). Log safe correlation IDs and
  redacted metadata instead.
applicability: Production logging and observability calls across services and handlers.
purpose: Prevent accidental credential or PII leakage into log aggregators and monitoring systems.
paths:
  - src/**
---

Evaluate only fields and expressions explicitly passed to log or telemetry calls in the file under review.
