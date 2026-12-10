# Documentation index

## Guides

| Page | Purpose |
| --- | --- |
| [spec-workflow.md](spec-workflow.md) | Tells how to write and change specs. |
| [guardrails.md](guardrails.md) | Tells what each check does and how to repair a failure. |
| [testing.md](testing.md) | Tells how the tests are laid out, how to run a part of them, and how a test waits. |
| [references.md](references.md) | Links the outside sources of truth. |
| [gallery.md](gallery.md) | Tells how to write the gallery of screen states, show its scenes and add a mock approach. |
| [visual-identity.md](visual-identity.md) | Tells what makes the look of `lott` its own, and why. |

## Decision records

| Page | Purpose |
| --- | --- |
| [0001-rust-and-ratatui.md](decisions/0001-rust-and-ratatui.md) | Records why the stack is Rust with Ratatui. |
| [0002-acp-v1-behind-a-seam.md](decisions/0002-acp-v1-behind-a-seam.md) | Records why the protocol was ACP v1 only. Record 0007 replaces it. |
| [0003-openspec.md](decisions/0003-openspec.md) | Records why the spec framework is OpenSpec. |
| [0004-guardrail-checks.md](decisions/0004-guardrail-checks.md) | Records why eight checks guard each change. |
| [0005-platforms.md](decisions/0005-platforms.md) | Records why the platforms are Linux and macOS. |
| [0006-layered-architecture.md](decisions/0006-layered-architecture.md) | Records why the architecture has layered crates. |
| [0007-acp-v1-default-v2-opt-in.md](decisions/0007-acp-v1-default-v2-opt-in.md) | Records why ACP v1 is the default and v2 is an option. |
| [0008-shape-of-the-tui.md](decisions/0008-shape-of-the-tui.md) | Records the shape of the terminal UI. Record 0011 replaces it. |
| [0009-scope-of-the-first-tui.md](decisions/0009-scope-of-the-first-tui.md) | Records the scope of the first terminal UI. Record 0010 replaces it. |
| [0010-signature-default-theme.md](decisions/0010-signature-default-theme.md) | Records the scope of the first terminal UI, with the signature theme `duet` as the default on truecolor terminals. Record 0012 replaces it. |
| [0011-shape-of-the-tui-with-duet.md](decisions/0011-shape-of-the-tui-with-duet.md) | Records the shape of the terminal UI with the structure of Duet: icon gutter, run rows, request bands and sheets. Record 0014 replaces it. |
| [0012-terminal-default-theme-and-live-background.md](decisions/0012-terminal-default-theme-and-live-background.md) | Records the scope of the first terminal UI, with the theme `terminal` as the default and a live light and dark change. Record 0013 replaces it. |
| [0013-remove-the-duet-theme.md](decisions/0013-remove-the-duet-theme.md) | Records the scope of the first terminal UI, with the theme `terminal` as the default and no theme `duet`. |
| [0014-shape-of-the-tui-with-tool-rows.md](decisions/0014-shape-of-the-tui-with-tool-rows.md) | Records the shape of the terminal UI with tool rows: one `Explored` row for reads, searches and fetches, and one tool row for each other tool call. Record 0017 replaces its row `Detail`. Record 0018 replaces its `Explored` row and its compact body. |
| [0015-fast-test-loop.md](decisions/0015-fast-test-loop.md) | Records why a task runs a part of the tests while it develops, the checks once for each tree, and the tests in nextest. |
| [0016-gallery.md](decisions/0016-gallery.md) | Records why each screen state is one scene file in a gallery, and how an approach of the look supplies the scenes. |
| [0017-quiet-detail-with-run-rows.md](decisions/0017-quiet-detail-with-run-rows.md) | Records why quiet detail is the default: one folded run row for the tool calls that follow each other. It replaces the row `Detail` of record 0014. Record 0018 replaces its description of `compact`. |
| [0018-own-tool-rows-and-a-short-compact-body.md](decisions/0018-own-tool-rows-and-a-short-compact-body.md) | Records why each tool call has its own row in compact and full detail, and why the compact body shows only running and failed output. It replaces the `Explored` row and the compact body of records 0014 and 0017. Record 0019 replaces its row `Diffs`. |
| [0019-diff-of-a-failed-edit-in-compact-detail.md](decisions/0019-diff-of-a-failed-edit-in-compact-detail.md) | Records why a failed tool call shows its cut diff in compact detail, and why `transcript.diff_lines` is a setting again. It replaces the row `Diffs` of record 0018. |

## Research

| Page | Purpose |
| --- | --- |
| [tui-survey.md](research/tui-survey.md) | Records what other terminal UIs do and what ACP gives a client. |
| [ui-identity.md](research/ui-identity.md) | Shows three sleek directions for the look of `lott` (Thread, Focus and their hybrid Duet), with Nerd Font icons and truecolor previews, and records the selected one. |
