---
name: explicit-outbound-timeouts
subject: Outbound network requests (HTTP, RPC, or external API clients).
requirement: >-
  Configure an explicit timeout or cancellable deadline on outbound network
  calls rather than relying on unbounded default client calls.
applicability: Outbound network calls in production code (exempt when a shared client constructed in this file already sets an explicit timeout).
purpose: Prevent stalled downstream services from exhausting worker pools and hanging user requests.
paths:
  - src/**
---

Evaluate only network calls and client configurations directly visible in the file under review.
