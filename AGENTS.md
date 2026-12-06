# Agent map

`lott` is a terminal UI for coding agents. It uses the Agent Client Protocol (ACP).
AI agents write and review all changes. This page is a table of contents.

## Read first

| Page | Read it to |
| --- | --- |
| [README.md](README.md) | Learn what `lott` is, its status and its platforms. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Find the crates, the layer rules and the data flow. |
| [docs/index.md](docs/index.md) | Find each page in `docs/`. |
| [docs/decisions/](docs/index.md#decision-records) | Learn why the project made each choice. |
| [docs/spec-workflow.md](docs/spec-workflow.md) | Write and change specs. |
| [docs/guardrails.md](docs/guardrails.md) | Understand each check and repair a failure. |
| [docs/references.md](docs/references.md) | Find the outside sources of truth. |

The specs are in `openspec/`.

## Rules

### Spec before code

Write the spec change in `openspec/` before you write code.
Follow [docs/spec-workflow.md](docs/spec-workflow.md).

### Check before each push

1. Run `mise install` to get the tools that `mise.toml` names.
2. Run `just check`.
3. Repair each failure.
4. Push only after `just check` passes.

### Layer rules

Obey the [layer rules](ARCHITECTURE.md#layer-rules) when you add a dependency.
`lott-core` is the base layer. The protocol library and the terminal libraries stay in their own crates.

### Conventional Commits

Write each commit message as [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) specifies.

```text
docs: add the architecture page
```

## Keep the map correct

- Give each fact one owner page. Link to that page from other pages.
- Change a page in the same change that makes it wrong.
- Add each new page in `docs/` to [docs/index.md](docs/index.md).
- To reverse a decision, add a new record that replaces the old record.
- Keep this file at 100 lines or fewer.
