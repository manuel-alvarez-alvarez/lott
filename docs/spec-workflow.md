# Spec workflow

Specs state what `lott` must do.
Each behavior change starts as an OpenSpec change.
The tree is in `openspec/`.

## OpenSpec CLI

The setup of `openspec/` used OpenSpec CLI version **2.3.0**.
The CLI needs Node.js 22.20.0 or later.
The CLI sends usage data by default. Set `OPENSPEC_TELEMETRY=0` to stop it.
`mise.toml` pins the same version, and `just check` runs the strict validation.
See [Guardrails](guardrails.md).
Run that version from the repository root:

```sh
npx -y @fission-ai/openspec@2.3.0 validate --all --strict
```

With no change and no spec, the command prints `No items found to validate.` and passes.
The commands below use the short name `openspec` for `npx -y @fission-ai/openspec@2.3.0`.

## Workflow

1. A spec task writes one change in `openspec/changes/<change-id>/`, with a proposal and delta specs.
2. The spec task settles each open point itself. See [Open points](#open-points).
3. The review accepts or rejects the change. No user acceptance is necessary.
4. Each code task implements one part of the change. Its tests cite the scenarios.
5. The last code task archives the change. The deltas then merge into `openspec/specs/`.

## Open points

An agent that finds an open point decides it and continues. It does not stop to ask.

1. Choose the option that agrees best with the goal, the current specs and the [decision records](index.md#decision-records).
   If two options agree equally, choose the smaller change.
2. Record each decision in `design.md`, under `## Decisions`, with the options and the reason for the choice.
   A reviewer or the user can then change it in a later task.
3. Ask the user only when no option can be chosen from these sources and a wrong choice is expensive to reverse.
   Examples: a decision record must be replaced, or the change removes behavior that the user named.
   Send all such points in one message, each with options and a recommendation, and continue with the recommendations meanwhile.

Do not ask the user to accept a spec, a plan or a summary.

## Stages

Each task goes through three stages: develop, review and merge.

| Task | Develop | Review | Merge |
| --- | --- | --- | --- |
| Spec task | Write the change. Record each decision. Validate it. | Check the proposal, the requirements, the scenarios and each decision against the goal. | Land the change. |
| Code task | Implement one part of the change. Cite the scenarios in the tests. | Check that each cited scenario exists and that its test proves it. | Land the code and its tests. |
| Last code task | Also archive the change. | Also check the merged specs in `openspec/specs/`. | Land the archive with the code. |

## Write a change

Use a `<change-id>` in lowercase kebab-case, such as `add-quit-key`.
A change has these files:

```text
openspec/changes/add-quit-key/
├── proposal.md
└── specs/
    └── app-shell/
        └── spec.md
```

`app-shell` is the name of a capability.
These files show the format. They are an example, not a spec of `lott`.

A change can also have these files:

- `design.md` gives the terms and the reasons that the delta specs share.
- `tasks.md` cuts the work into code tasks.

`proposal.md` says why the change is necessary and what it changes:

```markdown
## Why

The user needs a safe way to leave the application from the keyboard.

## What Changes

- Add a key that quits the application.
```

`specs/app-shell/spec.md` is a delta spec:

```markdown
## Purpose

The app shell controls the start, the layout and the exit of the application.

## ADDED Requirements

### Requirement: Quit key
The application SHALL exit when the user presses `q`.

#### Scenario: User presses q
- **WHEN** the user presses `q`
- **THEN** the application exits
```

### Requirements and scenarios

**Each requirement has one or more scenarios.**

- Write a requirement as `### Requirement: <name>`, then a sentence with `SHALL` or `MUST`.
- Write a scenario as `#### Scenario: <name>`, with `**WHEN**` and `**THEN**` items.
- Put each delta under `## ADDED Requirements`, `## MODIFIED Requirements`, `## REMOVED Requirements` or `## RENAMED Requirements`.
- In a `MODIFIED` delta, write the full new requirement with all its scenarios.
- Add `## Purpose` to the delta of a new capability. Without it, the archive writes a `TBD` placeholder.
- Keep the text of a requirement at 500 characters or fewer. The text is all lines before the first scenario.
- Put a table inside a scenario, after its `**THEN**` items. The scenario then checks each row.
- In a `MODIFIED` delta, keep the name of each scenario that the current spec has.

### Validate the change

```sh
openspec validate add-quit-key --strict
```

| Message | Meaning | Correction |
| --- | --- | --- |
| `ADDED "<name>" must include at least one scenario` | A requirement has no scenario. | Add a `#### Scenario:` block. |
| `Purpose section is still a placeholder` | A spec in `openspec/specs/` has the `TBD` purpose. | Write the purpose in that spec. |
| `Requirement text is very long (>500 characters)` | The text before the first scenario is too long. | Split the requirement, or move a table into a scenario. |
| `MODIFIED "<name>" omits scenario(s) the current spec still has` | A modified requirement dropped a scenario name. | Add a scenario with that name to the delta. |

## Cite a scenario in a test

Put one comment line above the test for each scenario that it proves:

```rust
// Scenario: app-shell > Quit key > User presses q
#[test]
fn q_exits_the_application() {
    // ...
}
```

The line has the form `// Scenario: <capability> > <requirement name> > <scenario name>`.

- Copy the three names exactly from the spec.
- Do not cite a file path. The archive moves the change, but the names stay the same.
- Find the scenario in `openspec/changes/<change-id>/specs/<capability>/spec.md` before the archive.
- Find it in `openspec/specs/<capability>/spec.md` after the archive.
- When a change renames a requirement or a scenario, update each comment that cites it.

## Archive the change

The last code task runs these steps:

1. Make sure that tests cite the scenarios of the change.
2. If the change has a `tasks.md`, mark each completed item.
3. Archive the change:

   ```sh
   openspec archive add-quit-key --yes
   ```

4. Validate the tree:

   ```sh
   openspec validate --all --strict
   ```

5. Commit the changes in `openspec/` with the code.

The command moves the change to `openspec/changes/archive/<date>-<change-id>/`.
It merges the deltas into `openspec/specs/<capability>/spec.md`.

`--yes` skips each confirmation prompt.
It also archives a change that has incomplete items in `tasks.md`.
Read the `Task status` line in the output.
