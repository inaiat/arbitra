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

## Common questions

### Why not just write an ESLint, Clippy, Ruff, or Semgrep rule?

Use deterministic linters whenever an exact AST pattern exists — they are faster, free, and 100% reproducible. Use Arbitra for decisions that depend on **intent and semantics**: whether `log.warn({ requestId, ...body })` leaks a password field from a type declared above, whether a domain port leaks framework concepts, or whether an error type belongs beside its operation.

### Does Arbitra send my code to third-party servers?

Arbitra itself has **zero telemetry**. Where code goes depends solely on the provider you configure: local **Ollama** keeps everything on your machine or runner; **Codex / Claude / AGY** reuse your existing SSO CLI session; and corporate OpenAI-compatible gateways can be locked down with `security.allowed_hosts` and `ARBITRA_ALLOWED_HOSTS`.

### Won't LLM review be slow or expensive in CI?

Locally, SSO CLIs (`codex`, `claude`, `agy`) and Ollama cost zero extra API keys. In GitHub Actions, [`inaiat/arbitra-action@v1`](./git-workflows.md) runs Qwen locally on Ubuntu runners with `cache: true` — warm PR re-runs hit the SQLite cache and skip Docker entirely (`0 model call(s)`, >90% faster). For high-volume repos with simple rules, `[fast_decision_model]` screens clean files in milliseconds with TypeSafe Jev.

### What if the model hallucinates a line number or gives a noisy finding?

Arbitra never trusts model-invented line numbers. Every finding quote is matched verbatim against the reviewed snapshot and marked `verified`, `ambiguous`, `unmatched`, or `unavailable`. Uncertain decisions return `inconclusive` (ignored by default under `--fail-on violation`), and you can roll out any new trait with `--fail-on never` first.

### Does it work with Cursor, VS Code, Windsurf, or Zed?

Yes. `arbitra mcp` speaks standard JSON-RPC 2.0 stdio MCP (protocol versions `2024-11-05` through `2025-11-25`) and works with any MCP client via a 5-line `mcpServers` JSON entry. See [MCP Server & Agents](./mcp-setup.md).

[Get started](./quickstart.md) · [Starter Traits Gallery](./starter-traits.md) · [Write a trait](./traits.md) · [Set up CI](./git-workflows.md) · [Understand detection](./detection.md)
