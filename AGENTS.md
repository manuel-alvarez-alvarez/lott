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
| [docs/testing.md](docs/testing.md) | Lay out, run and write tests. |
| [docs/references.md](docs/references.md) | Find the outside sources of truth. |

The specs are in `openspec/`.

## Rules

### Spec before code

Write the spec change in `openspec/` before you write code.
Follow [docs/spec-workflow.md](docs/spec-workflow.md).

### Decide open points

Decide each open point yourself, record the decision, and continue.
Ask the user only as [Open points](docs/spec-workflow.md#open-points) tells.

### Test loop

1. Run `mise install` to get the tools that `mise.toml` names.
2. While you develop, run only the tests of the crate and the module that you change:
   `cargo nextest run -p <crate> <module>::`. [Testing](docs/testing.md) tells how.
3. Run `just check-once` once, before you commit. Repair each failure.
4. A review or a merge also runs `just check-once`. It skips the checks of a tree that passed before.
5. Push only after `just check` passes for the tree that you push.

### Tests wait for events

A test never sleeps for a fixed time to wait for an effect.
It waits until the output, a file or the process shows the effect, with a time limit that fails the test.
To prove that nothing happens, send a second input whose effect shows, then check the first.
A test that measures a real time, such as a timeout of `lott`, can wait for that time.
[Testing](docs/testing.md#waits) shows the helpers.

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
