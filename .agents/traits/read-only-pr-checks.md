---
name: read-only-pr-checks
subject: GitHub Actions jobs that check out and review pull requests.
requirement: >-
  Give the checkout read-only access to repository contents. A workflow-level
  or job-level permissions block with contents set to read is sufficient.
  Flag missing permissions or an explicit contents write grant.
applicability: Workflows triggered by pull_request that check out the proposed changes.
purpose: Prevent review jobs from writing to the repository.
paths:
  - .github/workflows/*.yml
  - .github/workflows/*.yaml
---
