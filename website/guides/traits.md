# Writing Traits

A **trait** is a single, atomic engineering standard stored as a Markdown file with YAML frontmatter in `.agents/traits/<name>.md`. Because traits live beside your code in Git, they go through pull requests just like any other architectural decision.

## Trait file format

Every file must begin with `---` YAML frontmatter, and its filename stem must match the `name` field:

```md
---
name: colocate-small-domain-errors
subject: Small domain-specific error types.
requirement: >-
  Define small domain-specific error types alongside the domain operations that
  produce them rather than creating standalone error modules, unless separate
  ownership or dependency constraints justify a separate module.
applicability: Domain modules under src/domain.
purpose: Keep small error definitions close to their meaning and avoid unnecessary fragmentation.
paths:
  - src/domain/**/*.ts
---

Optional Markdown context: examples, counter-examples, or diff snippets that clarify
intent without introducing hidden extra obligations.
```

### Frontmatter fields

| Field                     | Required | Rules & behavior                                                                                                                                |
| ------------------------- | -------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `name`                    | Yes      | Unique kebab-case (`^[a-z0-9]+(?:-[a-z0-9]+)*$`), max 80 chars, no `trait-` prefix, must match `<name>.md`                                      |
| `subject`                 | Yes      | What artifact, call site, or pattern the model should identify and assess                                                                       |
| `requirement`             | Yes      | Authoritative, standalone criterion enforced on the subject                                                                                     |
| `applicability`           | No       | Natural-language scope and exceptions (omit when unused; blank values are rejected)                                                             |
| `purpose`                 | Yes      | Explains _why_ the rule matters without adding extra unstated obligations                                                                       |
| `paths`                   | No       | Array of glob patterns (e.g. `src/**/*.ts`) restricting which relative paths are evaluated                                                      |
| `tier`                    | No       | Optional routing hint: `default` (omitted) or `fast` to route atomic traits through `[fast_decision_model]` when configured (falls back safely) |
| Markdown body (`context`) | No       | Supporting guidance, examples, or diffs — explains intent only                                                                                  |

> [!TIP]
> Keep each trait atomic. When you propose a compound rule via MCP `derive_trait`, Arbitra automatically checks atomicity and can decompose it into separate traits or reconcile conflicts against existing rules before writing. Need inspiration? Browse 10 ready-to-copy rules in the [Starter Traits Gallery](./starter-traits.md).

## Multi-directory layering

Configure multiple directories in `arbitra.toml` to share organization-wide traits while allowing repository-level overrides:

```toml
trait_dirs = [".agents/org-traits", ".agents/traits"]
```

- Directories are merged in order; **later entries override earlier ones** with the same `name`.
- Writes from `derive_trait` always target the **last (primary) directory** (`[repo]` layer). Earlier layers are read-only (`[shared]`).
- Run `arbitra list` to inspect the active layer and path of every effective trait.

## File-scoped ignore directives

When a specific file has a justified exception, place a leading ignore directive **before any non-comment code line** with a non-empty reason:

```ts
// arbitra-ignore-file colocate-small-domain-errors: Shared wire contract across packages.
// traits-ignore-file legacy-rule: Compatible syntax is also supported.
```

Block comments, HTML comments, and hash comments are supported according to the file's comment syntax:

```css
/* arbitra-ignore-file no-raw-colors: Print stylesheet requires literal black. */
#header {
  color: #000;
}
```

```python
#!/usr/bin/env python3
# arbitra-ignore-file typed-returns: Dynamic plugin loader shim.
def load(name): ...
```

```html
<!-- arbitra-ignore-file no-inline-script: Theme bootstrap before first paint. -->
<!doctype html>
```

### Guardrails against accidental bypasses

- Directives **must** include a colon and a non-empty reason (`<name>: <reason>`). Missing reasons are ignored.
- Scanning stops immediately at the first non-comment code token — including inline code after a block comment (`/* banner */ const x = 1;`).
- Comment syntax is path-aware: CSS selectors (`#header`), C preprocessor lines (`#include`), Rust attributes (`#[derive(...)]`, `#![allow(...)]`), and Markdown headings (`# Title`) are never mistaken for `#` comments.
- Leading license banners (`/* ... */`) and line-1 shebangs (`#!`) are traversed cleanly before directives.

## Safe concurrent writes

`TraitStore` serializes writers with a directory lock on Unix (and `.arbitra/store.lock` on non-Unix platforms) and checks the SHA-256 snapshot version before committing. Each file is staged to a temporary file and atomically replaced, rejecting raw concurrent edits made outside Arbitra before touching other targets while keeping `.agents/traits/` free of local state files.
