# Why Arbitra?

You asked for the same change in three pull requests. The next developer starts with a fresh chat. How will they know what the team decided?

Arbitra turns a recurring review comment into a **trait**, a Markdown rule you review and version alongside the code. Run it against work by people or agents from the terminal, through MCP or in CI.

## From a review comment to a check

Imagine this contract in `src/domain/checkpoint.port.ts`. The type checker accepts it, but every caller has to understand how LangGraph stores state.

```ts
import type { BaseCheckpointSaver } from "@langchain/langgraph";

export interface CheckpointPort {
  getSaver(): BaseCheckpointSaver;
}
```

> We only need to save a checkpoint. Can we keep LangGraph inside the adapter so switching providers won't change the domain API?

Save the decision in `.agents/traits/domain-language-ports.md` or ask an agent to propose it with [derive_trait](./mcp-setup.md). Review the proposed scope and exceptions before approving it.

```md
---
name: domain-language-ports
subject: Public methods on domain ports.
requirement: >-
  Use domain-owned abstractions for inputs and return values.
  Keep framework-specific types inside infrastructure adapters.
purpose: Allow the team to change providers without changing domain contracts.
paths:
  - src/domain/**/*.ts
---
```

With the file changed in your working tree, run:

```sh
arbitra validate
arbitra check --diff
```

A reviewer might see a finding on `getSaver(): BaseCheckpointSaver;`. It exposes a library object to every caller. If the domain already defines `Checkpoint`, the port can express the operation directly:

```ts
export interface CheckpointPort {
  save(conversationId: string, checkpoint: Checkpoint): Promise<void>;
}
```

The adapter now handles the conversion. Run the check again and review the result. Commit the trait with the change so the next pull request can use it.

## Why use Arbitra alongside skills?

A skill can teach an agent how to write an adapter and run a review script. Arbitra supplies the review engine. The team can run the same checks even when the author never used the skill.

| Tool               | Question                                  | Example                                            |
| ------------------ | ----------------------------------------- | -------------------------------------------------- |
| Linter             | Can we decide this from an exact pattern? | Block imports from a specific module.              |
| Skill or AGENTS.md | How should the agent work?                | Create the adapter, register it and run the tests. |
| Arbitra trait      | Does the design respect our decision?     | Does the public contract expose framework details? |
| Test               | Does the implementation behave correctly? | Can we restore a saved checkpoint?                 |

The [bundled skill](../../skills/arbitra/SKILL.md) asks the agent to propose lasting preferences and run `check_traits` after edits. In CI, the CLI can apply the same catalog to human contributions.

## Adopting a rule as a team

1. Pick a repeated comment. Include its rationale and limit it to relevant paths.
2. Try it on both a known violation and a valid exception. Use `--fail-on never` to review findings before making them blocking.
3. Inspect coverage. Zero assessments means nothing was reviewed. Tune broad rules and review exceptions in Git.

Applicable traits can share a model call. Arbitra caches decisions separately by trait and code excerpt, so changing one rule lets other valid entries stay in use.

## One configuration for a monorepo

If the API and worker follow the same domain rule, the team can keep one configuration at the root and commit the trait once. Its `paths` field determines which packages and files the rule covers.

The CLI and MCP can reuse assessments from the same local SQLite database. After checking both packages, edit only the API and run the check again. If the model, rule and worker context stay the same, Arbitra reuses the worker assessment without another model call.

[Configure a monorepo and see what SQLite stores](./configuration.md#monorepo).

## What verified evidence means

Arbitra verifies that a quote identifies a unique location in the reviewed snapshot. The model can still misinterpret the rule or miss a violation. Confirm the judgment in review and prefer deterministic checks whenever possible.

[Get started](./quickstart.md) · [Write a trait](./traits.md) · [Set up CI](./git-workflows.md) · [Understand detection](./detection.md)
