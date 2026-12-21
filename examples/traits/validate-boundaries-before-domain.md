---
name: validate-boundaries-before-domain
subject: Untrusted request payloads, query parameters, and webhook inputs in HTTP handlers.
requirement: >-
  Parse and validate untrusted external inputs at the HTTP or controller boundary
  using a schema or explicit boundary parser before passing values into domain
  services or repositories. Avoid unchecked type assertions (`as ...`) on raw
  request bodies.
applicability: HTTP routes, controllers, and webhook endpoints handling external input.
purpose: Keep invalid data out of domain logic and ensure callers receive clear 4xx validation errors.
paths:
  - src/routes/**/*.ts
  - src/controllers/**/*.ts
---

Evaluate only the boundary handling implemented directly in the file under review.
