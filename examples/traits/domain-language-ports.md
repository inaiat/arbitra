---
name: domain-language-ports
subject: Public interfaces and port signatures in the domain layer.
requirement: >-
  Use domain-owned types for inputs and return values on domain ports. Keep
  framework, ORM, SDK, and transport-specific types confined to infrastructure
  adapters rather than leaking them into domain contracts.
applicability: Public interfaces, traits, and port definitions inside domain modules.
purpose: Allow changing infrastructure providers without breaking domain APIs or callers.
paths:
  - src/domain/**/*.ts
---

Prefer expressing operations in terms of domain concepts:

```ts
// Violation: exposes LangGraph storage details to every domain caller
export interface CheckpointPort {
  getSaver(): BaseCheckpointSaver;
}

// Compliant: adapter translates between domain Checkpoint and the storage SDK
export interface CheckpointPort {
  save(conversationId: string, checkpoint: Checkpoint): Promise<void>;
}
```
