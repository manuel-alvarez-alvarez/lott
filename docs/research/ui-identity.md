# UI identity of lott

- Date: 2026-12-07
- Round: four. Each round and the decision of the user in it are in the section [Rounds and decisions](#rounds-and-decisions).
- Use: input for the spec task that gives `lott` a signature look. That task reads the section [Selected direction](#selected-direction).
- Extends: [Survey of terminal UIs for coding agents](tui-survey.md). This page does not repeat that survey.

This page shows three sleek directions for the look of `lott`: Thread, Focus and Duet.
Thread and Focus are the refined forms of the two round-three directions that the user liked. Duet is a hybrid of the two.
In each one, the conversation, the questions, the permission requests and the thoughts have the most weight. Tool calls fold to one row until the user selects them.
Each direction uses Nerd Font icons, with a Unicode fallback and an ASCII fallback.
The user selected Duet. The section [Selected direction](#selected-direction) records the selection.

## Question

Which sleek look gives `lott` its own identity in a truecolor terminal, puts the conversation first, and uses icons?

The answer must obey these fixed points:

| Fixed point | Source |
| --- | --- |
| The look is sleek and refined. Loud blocks, heavy decoration and themed metaphors are a failure. | The user, for round three |
| The conversation, the questions, the permission requests and the thoughts have the most visual weight. | The user, for round three |
| A tool call takes little space by default. It opens only when the user selects it. The frames show both states. | The user, for round three |
| Icons come from Nerd Fonts, with automatic detection and a standard Unicode fallback. A setting forces the icons on or off. | The user, for round three |
| Truecolor comes first. The structure is free. Each direction lists its differences from [0008](../decisions/0008-shape-of-the-tui.md). | The user, for round two |
| The default keys stay. Help, palette, hints and the first screen can change. | The user, for this task |
| A signature truecolor theme becomes the default on truecolor terminals. | The user, for this task |
| At 16 colours, in ASCII and at 40 by 10, the screen stays usable. It does not need the full look. | The user, for round two |
| Each text colour has a contrast ratio of 4.5:1 or more on its background. | [themes spec, Contrast](../../openspec/specs/themes/spec.md#requirement-contrast) |
| With `ui.ascii = true`, each character that `lott` adds is from U+0020 to U+007E. | [accessibility spec, ASCII symbols](../../openspec/specs/accessibility/spec.md#requirement-ascii-symbols) |
| Colour is never the only signal. | [accessibility spec](../../openspec/specs/accessibility/spec.md#requirement-colour-is-never-the-only-signal) |
| Each action is reachable at 40 columns and 10 rows. | [accessibility spec](../../openspec/specs/accessibility/spec.md#requirement-use-at-the-smallest-screen) |
| With `ui.animations = false`, nothing moves. | [accessibility spec, No animation](../../openspec/specs/accessibility/spec.md#requirement-no-animation) |

The signature default theme changes a part of [0009](../decisions/0009-scope-of-the-first-tui.md): today the default theme takes its colours from the terminal.
The spec task must add a decision record that replaces that row.

## Rounds and decisions

| Round | Directions | Decision of the user |
| --- | --- | --- |
| One | Margin (teal marks in a margin), Ledger (brass, label gutter, rounded boxes), Aurora (violet to mint planes) | Rejected all three as too plain and too common. |
| Two | Transit (a transit-line rail), Slab (yellow and black slabs), Blueprint (a technical drawing) | Rejected all three. The user asked for a sleek look, content first, compact tool rows and icons: "None of them, I prefer something more sleek where the conversation, questions, permissions thinking blocks are the most important and tools take little space unless selected, also can we play with a font with several icons so we can add them in the TUI?" |
| Three | Thread, Focus, Halo (a spotlight with a header bar, an icon strip and an inspector) | Liked Thread and Focus and asked for one more iteration: "Getting better, like thread and focus, can you iterate a little bit more?" The user did not continue with Halo. |
| Four | Refined Thread, refined Focus, Duet (a hybrid of the two) | Selected Duet, with no changes. Refined Thread and refined Focus stay on this page as directions that the user did not select. |

The preview files of rounds one to three are removed. The refined Thread and Focus replace the round-three files of the same name.

## How other terminal UIs build an identity

A research agent read the source code at the pinned commits below, the official pages, and the strings of the Claude Code npm binary.
This task checked the rows marked "checked" against the source again.

| Product | Signature colour | Marks | Lines | First screen and wording | Source |
| --- | --- | --- | --- | --- | --- |
| Claude Code 2.1.337 | Token `claude` = `#D77757`, "Primary brand accent, used for the spinner and assistant label". Six themes, with `auto` light or dark, daltonized and ANSI variants. | `●` or `⏺` bullet, `⎿` result connector, `· ✢ * ✶ ✻ ✽` spinner, `❯` pointer | Rounded input box. Top rules on panels. No box around a message. | "Welcome to Claude Code" in the brand colour and the block mascot. 187 playful spinner verbs. | [Terminal config](https://code.claude.com/docs/en/terminal-config) (checked), strings of `@anthropic-ai/claude-code-linux-x64@2.1.337` |
| Codex CLI | Accent `#63A8F8`, "ChatGPT Blue 200". Its style guide still says "Use ANSI `magenta`" and "Avoid ANSI `blue`": the guide is out of date. | `›` user and composer mark, `•` bullet, `└` detail connector, braille spinner | Rounded box around the session header only. User message on a tinted band. | "Welcome to Codex" with an animation. 59 tips. | [`style.rs` L26-30](https://github.com/openai/codex/blob/d4b236c37e48c5b1e990c3a794aee6d572b5c748/codex-rs/tui/src/style.rs) (checked), [`styles.md` L25, L36](https://github.com/openai/codex/blob/d4b236c37e48c5b1e990c3a794aee6d572b5c748/codex-rs/tui/styles.md) (checked), [`messages.rs` L301](https://github.com/openai/codex/blob/d4b236c37e48c5b1e990c3a794aee6d572b5c748/codex-rs/tui/src/history_cell/messages.rs) (checked) |
| OpenCode | Default theme `opencode` with blue `#7699FE`. The old peach `#FAB283` moved to `opencode-classic`. 34 themes. | `→ ← ✱ % ◈ ⚙` tool icons by kind, braille spinner | Only a heavy left and right rule `┃`, with no corners. | Two-tone block wordmark: "open" muted, "code" bold. | [`border.ts`](https://github.com/anomalyco/opencode/blob/b76f34a50a1376c9ef800ee5abb542080aae96bb/packages/tui/src/ui/border.ts) (checked), [Themes](https://opencode.ai/docs/themes/) |
| Crush | Theme Charmtone Pantera: Charple `#6B50FF`, Dolly `#FF60FF`, Bok `#68FFD6`. | `●` pending, `✓` success, `×` error, `◇` model, `↳` | Left rule only on messages: `│`, and `▌` with the focus. Rounded dialogs. | Wordmark with a Dolly-to-Charple gradient. One letter stretches at random on each run. | [`themes.go` L57](https://github.com/charmbracelet/crush/blob/370a12fc924cd550e0290e70d0a15a60fa2714d1/internal/ui/styles/themes.go) (checked), [charmtone](https://github.com/charmbracelet/x/blob/main/exp/charmtone/charmtone.go) |
| Gemini CLI | Gradient `#4796E4`, `#847ACE`, `#C3677F` (blue, violet, rose) in dark and light. Automatic switch between light and dark. Colour-blind themes. | `>` user, `✦` model, `✓ o ⊷ ? - x` tool status | Rounded boxes around tool groups. Input on a tinted band, no border. | Small chevron icon in the gradient, then "Tips for getting started". Witty phrases, now off by default. | [`theme.ts` L205](https://github.com/google-gemini/gemini-cli/blob/8ba1fdb293b6647f5f66a0a2fe91cb590d16b6f6/packages/cli/src/ui/themes/theme.ts) (checked), [`GeminiMessage.tsx` L28](https://github.com/google-gemini/gemini-cli/blob/8ba1fdb293b6647f5f66a0a2fe91cb590d16b6f6/packages/cli/src/ui/components/messages/GeminiMessage.tsx) (checked) |
| Amp | Not found in a primary source. | Not found | Not found | Amp removed custom themes: "Custom themes made it harder to keep the CLI legible, polished, and recognizably Amp. We'd rather ship one good interface than support many broken-looking ones." | [Amp, Rebuilt](https://ampcode.com/news/neo), 2026-05-06 (checked) |
| Helix, an editor | Violet default palette: lilac `#dbbfef`, midnight `#3b224c`. Falls back to `base16_default` without truecolor. | Not part of the survey | Not part of the survey | Separate light and dark themes, with detection of the terminal mode. | [`theme.toml`](https://github.com/helix-editor/helix/blob/ffcec2e/theme.toml), [`theme.rs` L252-258](https://github.com/helix-editor/helix/blob/ffcec2e/helix-view/src/theme.rs), [Themes](https://docs.helix-editor.com/themes.html) |
| lazygit | ANSI only. It takes the palette of the terminal. | `●∙∙` spinner | Rounded borders by default. | Not part of the survey | [`Config.md`](https://github.com/jesseduffield/lazygit/blob/b2ddb9b/docs/Config.md) |

What the products have in common:

1. One signature hue on neutral greys. Green and red stay for success and failure.
2. No box around the transcript. Marks in a left gutter or a left rule carry the structure. Rounded boxes stay for dialogs, headers and groups.
3. The brand lives on the first screen: a wordmark, a mascot or an icon, often with a gradient.
4. Motion and playful words give personality: the spinner verbs of Claude Code, the witty phrases of Gemini CLI. Codex CLI has a reduced motion mode that shows a still `◌` ([`motion.rs` L62-64](https://github.com/openai/codex/blob/d4b236c37e48c5b1e990c3a794aee6d572b5c748/codex-rs/tui/src/motion.rs), checked). Gemini CLI turned its witty phrases off by default ([`settingsSchema.ts` L858-873](https://github.com/google-gemini/gemini-cli/blob/8ba1fdb293b6647f5f66a0a2fe91cb590d16b6f6/packages/cli/src/config/settingsSchema.ts)).

Structure beyond one column:

- Crush draws a side panel with the logo, the session title, the directory, the model, the changed files, LSP servers, MCP servers and skills ([`sidebar.go` L118-177](https://github.com/charmbracelet/crush/blob/370a12fc924cd550e0290e70d0a15a60fa2714d1/internal/ui/model/sidebar.go), checked).
- OpenCode draws a session side panel of fixed width ([`sidebar.tsx`](https://github.com/anomalyco/opencode/blob/b76f34a50a1376c9ef800ee5abb542080aae96bb/packages/tui/src/routes/session/sidebar.tsx), checked). Plug-ins fill it with context, to-dos, limits and MCP servers ([`feature-plugins/sidebar`](https://github.com/anomalyco/opencode/tree/b76f34a50a1376c9ef800ee5abb542080aae96bb/packages/tui/src/feature-plugins/sidebar), checked).

What this means for `lott`:

- Each common signature colour is taken: orange (Claude Code), blue as an accent (Codex CLI, OpenCode), violet and pink (Crush, Gemini CLI).
- The survey records no product that aligns the user message to the right.
- A side panel with session data is common (Crush, OpenCode). A side panel is only distinct when its content is different.
- The marks `›`, `└`, `✦`, `⏺` and `⎿` belong to other products. A direction that uses one of them for the same job looks like a copy.
- Amp states the case for one strong default look over many themes.

## Icons

### What a terminal program can do

A terminal program cannot embed a font.
`lott` writes characters and escape sequences. The terminal emulator selects the font and draws each glyph.
An icon at a Nerd Font code point shows only when the terminal has a font with that glyph: one that the terminal bundles, or one that the user installed.

### Terminals that bundle the Nerd Font symbols

The claim of the orchestrator was Ghostty, kitty and WezTerm. The sources confirm all three.

| Terminal | Bundles the symbols | Source | How `lott` detects it |
| --- | --- | --- | --- |
| Ghostty | Yes. Its embedded fonts include "Symbols-only nerd font", and the font grid adds it as a fallback. The documentation does not state it; the source does. | [`embedded.zig` L12-13](https://github.com/ghostty-org/ghostty/blob/896615c00448516560d52494990d8e85b1b3a5f1/src/font/embedded.zig), [`SharedGridSet.zig` L319-324](https://github.com/ghostty-org/ghostty/blob/896615c00448516560d52494990d8e85b1b3a5f1/src/font/SharedGridSet.zig) | `TERM_PROGRAM=ghostty` ([`Exec.zig` L737](https://github.com/ghostty-org/ghostty/blob/896615c00448516560d52494990d8e85b1b3a5f1/src/termio/Exec.zig)), or `TERM=xterm-ghostty` ([terminfo](https://ghostty.org/docs/help/terminfo)) |
| kitty | Yes, since 0.36.0: "Add NERD fonts builtin so that users don't have to install them". kitty uses it only for symbols that no system font has. | [Changelog 0.36.0](https://sw.kovidgoyal.net/kitty/changelog/#id38), [FAQ](https://sw.kovidgoyal.net/kitty/faq/#kitty-is-not-able-to-use-my-favorite-font) | `KITTY_WINDOW_ID` is set ([glossary](https://sw.kovidgoyal.net/kitty/glossary/#envvar-KITTY_WINDOW_ID)), or `TERM=xterm-kitty` |
| WezTerm | Yes: "WezTerm bundles JetBrains Mono, Nerd Font Symbols and Noto Color Emoji fonts". The page gives no version. | [Fonts](https://wezterm.org/config/fonts.html#font-related-configuration) | `TERM_PROGRAM=WezTerm` ([`config.rs` L1621](https://github.com/wezterm/wezterm/blob/c2c5f3edfa21106c9f2a96d7da6bacf5f214f165/config/src/config.rs)). `TERM` is `xterm-256color` by default, so it does not identify WezTerm. |
| Windows Terminal | No. It ships Cascadia Code and Cascadia Mono, and uses Cascadia Mono by default. | [Cascadia Code](https://learn.microsoft.com/en-us/windows/terminal/cascadia-code#cascadia-code-versions) | Not needed |
| Alacritty | No. Its built-in font covers box drawing and a few Powerline glyphs only. | [Configuration](https://alacritty.org/config-alacritty.html#s33) | Not needed |
| iTerm2, Apple Terminal, GNOME Terminal, foot | Not checked or not confirmed | None | Not needed |

### Rule for `lott`

These rules are the input for the spec task:

1. A new setting `ui.icons` takes `auto`, `nerd` or `unicode`. The default is `auto`.
2. With `auto`, `lott` uses Nerd Font icons when the terminal is Ghostty, kitty or WezTerm by the detection above. Each other terminal gets the Unicode fallback.
3. `nerd` forces the Nerd Font icons, for a user who installed a Nerd Font. `unicode` forces the fallback.
4. `ui.ascii = true` wins over `ui.icons`. Each icon then shows its ASCII fallback.
5. Inside tmux or over SSH, the detection variables can be absent or wrong: tmux sets `TERM_PROGRAM=tmux`. `auto` then gives the Unicode fallback. The user can set `nerd`.
6. Each icon takes one cell and has one space after it. The space gives the glyph room in terminals that draw a wide icon over two cells.

Thread uses Material Design filled icons, Focus uses Codicons, and Duet uses Material Design outline icons, all at Nerd Fonts 3.5.1 ([`glyphnames.json`](https://github.com/ryanoasis/nerd-fonts/blob/master/glyphnames.json)).
Their Unicode and ASCII fallbacks are the same, so that a change of theme keeps one fallback set.
The Unicode fallback keeps the present status marks `○ ● ✓ ✗ ⊘ ◌ ‖`.

## Weak points of the present screen

A scratch program outside the repository drew these frames.
It called `lott_tui::view` on a `TestBackend` of 80 by 24, at commit `fa42c12`.
Each file reference on this page is at commit `fa42c12`.
The inline snapshots in `crates/lott-tui/tests/it/screen.rs` and `crates/lott-tui/tests/it/transcript.rs` show the same parts at 40 by 10.

Present transcript with a permission request:

```text
○ Edit src/parser.rs · +1 -1
  src/parser.rs
    -    let n = s.len() - 1;
  1 +    let n = s.len();









┌──────────────────────────────────────────────────────────────────────────────┐
│Permission · Edit src/parser.rs                                               │
│src/parser.rs                                                                 │
│  -    let n = s.len() - 1;                                                   │
│1 +    let n = s.len();                                                       │
│❯ 1. [y] Yes                                                                  │
│  2. [a] Yes, and allow edits this session                                    │
│  3. [n] No, and tell Claude what to do                                       │
│Esc: interrupt · Ctrl+F: full view                                            │
└──────────────────────────────────────────────────────────────────────────────┘
Enter queue · Ctrl+X: interrupt and send                             Claude Code
```

Present command palette:

```text
┌Commands──────────────────────────────────────────────────────────────────────┐
│>                                                                             │
│Clear, interrupt or quit in layers  app.cancel_or_quit  ctrl+c                │
│Close the top view or interrupt the turn  app.interrupt  esc                  │
│Quit `lott`  app.quit                                                         │
│Stop `lott` as a job of the shell  app.suspend  ctrl+z                        │
│Draw the full screen again  app.redraw  ctrl+l                                │
│Open the help  app.help  f1                                                   │
│Open the command palette  app.palette  ctrl+p                                 │
│Open the status view  app.status                                              │
│Open the protocol log  app.protocol_log  f12                                  │
│Read the configuration file again  config.reload                              │
│Open the theme picker, or set the theme  theme.pick                           │
│Start the login  agent.login                                                  │
│Log out of the agent  agent.logout  The agent cannot log out                  │
│Start the agent process again  agent.restart                                  │
│Make a new session and show it  session.new  ctrl+n                           │
│Open the session list  session.list  f2                                       │
│Show the next live session  session.next  alt+.                               │
└──────────────────────────────────────────────────────────────────────────────┘
┌──────────────────────────────────────────────────────────────────────────────┐
│Ask Claude Code                                                               │
└──────────────────────────────────────────────────────────────────────────────┘
                                                                     Claude Code
```

| # | Weak point | Evidence |
| --- | --- | --- |
| 1 | The look has no owner. The default theme `terminal` uses only the 16 ANSI colours of the user's terminal, with `cyan` as the accent. Two terminals give two different looks. | [themes spec, terminal theme table](../../openspec/specs/themes/spec.md#requirement-role-values-of-the-terminal-theme), `crates/lott-tui/src/palette.rs:138` |
| 2 | The first screen of a session is one dim line: `Type a prompt. ? for help.` The name and the version show only before the session starts. | `crates/lott-core/src/transcript/mod.rs:34`, `crates/lott-tui/src/screen.rs:1671` |
| 3 | The composer box takes 3 rows for 1 line of text. Its border is the heaviest line on the screen and carries the least data. | `crates/lott-tui/src/screen.rs:398`, `crates/lott-tui/src/screen.rs:1763` |
| 4 | An overlay is a second full box on top of the composer box. Under an overlay the footer is empty, so it does not tell how to close the overlay. | `crates/lott-tui/src/screen.rs:166`, `crates/lott-tui/src/footer.rs:163` |
| 5 | Under a permission dialog, the footer still shows the composer hints `Enter queue · Ctrl+X: interrupt and send`. The keys go to the dialog. | Frame above. `crates/lott-tui/src/footer.rs:163` checks overlays and dialogs, not the permission request. |
| 6 | The diff of a permission request shows two times: in the transcript and in the dialog. | Frame above. `crates/lott-core/src/permission.rs:382` |
| 7 | The mark `>` has five meanings: user prompt, palette filter, history search filter, selected row without colour, selected review line. | `crates/lott-core/src/transcript/blocks.rs:167`, `crates/lott-tui/src/screen.rs:645`, `crates/lott-tui/src/screen.rs:553`, `crates/lott-tui/src/screen.rs:632`, `crates/lott-core/src/review.rs:311` |
| 8 | Keys have two spellings. The footer writes `Ctrl+X`. The palette and the help write `ctrl+c`. | `crates/lott-core/src/key.rs:126`, `crates/lott-core/src/commands.rs:184` |
| 9 | A palette row is `description  id  key` with no columns. Markdown backticks show as text: ``Quit `lott` ``. The list of 54 commands has no groups. | `crates/lott-tui/src/screen.rs:656`, `crates/lott-core/src/action/table.rs:24` |
| 10 | The help is one flat list of keys and descriptions with no columns and no groups. Some descriptions end with a full stop, others do not. | `crates/lott-tui/src/screen.rs:685`, `crates/lott-core/src/action/table.rs:440` |
| 11 | The diff gutter gives a removed line no number. The numbers and the signs do not align: `    -` against `  2 +`. | `crates/lott-core/src/transcript/diff.rs:405` |
| 12 | Agent text has no mark and no indent. Only the status mark tells a tool row from agent text. | Frame above. `crates/lott-core/src/transcript/blocks.rs:74` |

## The three directions

| Named point | Thread | Focus | Duet |
| --- | --- | --- | --- |
| Principle | The session is a chat thread. | One calm column; colour only where the user must act. | A conversation on one calm column. |
| Structure | User messages right-aligned in bubbles. Agent messages and all other items on one text column behind a jade avatar. | One column with an icon gutter. No rules in the transcript. | One column with an icon gutter. User messages on a plane as wide as their text. |
| Density | Airy: one empty row between items | Dense: tool rows touch | Medium: one empty row between items, one row for each run of tool calls |
| Colour | Jade `#3fd6a0` for the agent and the active parts, on slate `#121417` | Graphite greys. Amber `#ffb02e` only for questions, permission requests and the composer. | Graphite greys. Jade for the agent and the composer. Amber only for questions and permission requests. |
| Icon style | Material Design, filled (`nf-md-*`) | Codicons, outline (`nf-cod-*`) | Material Design, outline (`nf-md-*-outline`) |
| Tool calls, folded | One row for each run: kind icons, counts and the last tool | One row for each tool call; one row for a group of reads and searches | One row for each run, in words: `explored 2 files · edited parser.rs +1 −1 · ran cargo test` |
| Tool calls, selected | Open in place, under the row | Open in place, behind a hairline `│` | Open in place, behind a hairline `│` |
| Thoughts | A tinted card | Italic text, one grey step under the agent text | A tinted card on the text column |
| Permission and question | A card in the thread, with a grey border | An amber band in the place of the composer | An amber band in the flow of the conversation; the composer stays |
| Transcript rows at 80 by 24 | 22 | 21 | 21 |

Each direction paints its own canvas on truecolor terminals.
Each palette has a dark variant and a light variant.
`lott` selects the variant with the background rule of the [themes spec](../../openspec/specs/themes/spec.md#requirement-background), as it does for the theme `terminal`.

Each direction keeps these parts the same:

- Each default key. The frames show only default keys.
- The selection works with the present actions. `F3` opens the viewer, which has the item cursor. `[` and `]` move the cursor to the tool call before or after. `Enter` opens or folds the item. `a` opens or folds all items. `Ctrl+O` opens or folds all tool calls on the main screen. `Alt+T` shows or folds the thoughts.
- One session on the screen. `Ctrl+C`, the queue and the permission dialog work as [0008](../decisions/0008-shape-of-the-tui.md) states.
- The `+` and `-` signs in the first column of a diff line, and old and new line numbers in the diff gutter. This repairs weak point 11.
- One spelling for each key. This repairs weak point 8.
- Footer hints for the view that has the keys. This repairs weak points 4 and 5.
- The diff of a permission request shows only in the dialog. This repairs weak point 6.
- A different mark for text input and for the selected row. This repairs weak point 7.
- At 40 by 10, each overlay and each dialog uses the full screen, as the accessibility spec states.

### Tool row states

Each direction shows a tool row in six states, in the frame "States of a tool row":

| State | What changes |
| --- | --- |
| Folded | The default: one row, dim, with the status icon and the time on the right. |
| Running | The running tool turns bright, the status icon turns, and the last lines of a running command show under the row. |
| Waits for a permission answer | The status shows `waits for you` in the attention colour. Focus and Duet add an amber bar in column 0. |
| Failed | The status icon and the time turn red, and the error shows under the row, as the tool-calls spec states for a failed tool call. |
| Selected | The `F3` cursor puts a bar in column 0 and a selection plane on the row. The row stays folded. |
| Opened | `Enter` shows the tool calls of the run and their detail, in place. |

### Changes to the present specs

Each direction changes the present specs in the same ways:

- Compact detail folds a diff too. Today a diff shows in compact detail ([tool-calls spec](../../openspec/specs/tool-calls/spec.md#requirement-diff-in-compact-detail)). A failed tool call and a running command still show their output.
- Each direction adds roles. Each palette table lists them. `canvas_background` is the base plane that `lott` paints.
- The reference background of the contrast check is the direction's own canvas, not `#1e1e1e` or `#ffffff`.
- The present rule for fixed themes forbids a change with the background. The spec task must change that rule for the signature theme.

### Frames and preview files

All mock frames show the same story: the user asks Claude Code to fix a parser test. The question frame shows a second story.
A frame on this page shows the cells, with the Unicode fallback in the place of each Nerd Font icon. Most Markdown viewers have no Nerd Font.
The preview files show the colours and the Nerd Font icons.

To see a preview, run this command in Ghostty, kitty or WezTerm, with 120 columns or more:

```sh
cat docs/research/ui-identity/duet.ansi
```

Each preview file has these frames, in this order:

1. The nine frames at 80 by 24, dark variant, Nerd Font icons.
2. The transcript at 120 by 36, dark variant, Nerd Font icons.
3. The folded transcript and the permission dialog in the light variant.
4. The folded transcript with the Unicode fallback, in truecolor and then at 16 colours.
5. The permission dialog in ASCII.
6. The transcript at 40 by 10, in truecolor, and then at 16 colours in ASCII.

### Thread

**Principle:** the session is a chat thread.
The user's messages sit on the right in bubbles. Everything else sits on one text column behind the jade agent avatar. A run of tool calls folds into one row.

**Signature:** right-aligned bubbles, the jade avatar, and permission requests and questions as cards inside the thread.

#### Changes to Thread from round three

| Weak point in round three | Change in round four |
| --- | --- |
| Alignment: the agent text, the thought card and the tool row started at three different columns. | Each item starts at column 5. The avatar is in column 2. A card keeps 2 columns of inner padding. |
| Colour balance: jade marked both avatars, the card border and the tool chevron, so jade lost its meaning. | Jade marks only the agent avatar, the active composer and the selected option. The user avatar is grey. The card border is grey. |
| The bubble had a jade tint, which competed with the agent. | The bubble is a neutral slate plane. |
| The tool row was a long sentence with three icons and verbs, near the full width. | The row is shorter: kind icons with a count or a file name, then the status on the right. |
| The thought card spanned the full width and showed `Alt+T all`. | The card is as wide as its text. The hint moved to the footer. |
| The permission card had a jade border and empty rows. | The border is grey, the empty rows are gone, and each option key is a chip. `Ctrl+F` moved to the footer. |
| States of a tool row: round three showed only folded and opened. | The frame "States of a tool row" shows all six states. |
| The footer showed four hints. | The footer shows three hints. |

#### What makes Thread different

| Product | Difference |
| --- | --- |
| Claude Code | Claude Code marks each item with an orange `⏺` on the left. Thread puts the user on the right in a bubble and folds a run of tool calls into one row. |
| Codex CLI | Codex CLI shows the user on a full-width tinted band with `›`. Thread's user bubble is only as wide as its text, on the right. |
| OpenCode | OpenCode draws a heavy `┃` on both sides of each message. Thread draws no rule; the bubble and the avatar carry the structure. |
| Crush | Crush uses violet and pink, a `│` rule on each message and a side panel. Thread uses jade, no rule and no side panel. Crush uses mint only as a third colour. |
| Gemini CLI | Gemini CLI puts rounded boxes around tool groups. Thread folds the tools to one row and keeps its rounded card for requests. |
| Amp | The survey found no primary source for the look of Amp. Thread follows the case of Amp for one strong default look. |
| Helix | Helix is violet. Thread is jade on slate. |
| lazygit | lazygit uses ANSI colours and boxes around panels. Thread paints in truecolor and has no panel. |

#### Differences of Thread from decision record 0008

| Topic in 0008 | 0008 | Thread |
| --- | --- | --- |
| Detail | Compact by default. One key shows all detail. | Compact folds more: all tool calls between two messages fold into one row. `Ctrl+O` still shows all. |
| Permission requests | A dialog takes the keys until the user answers. | The dialog is a card at the end of the thread and takes the keys. The composer row stays, dim, with `Answer the request above`. |
| Layout | One column: transcript, live area, composer, footer | The column stays. User messages align to the right. The live area is a row behind the agent avatar. |
| Overlays | All other views are overlays. | Overlays stay, as floating cards over the thread. |

#### Icons of Thread

| Meaning | Nerd Font icon | Code point | Unicode fallback | ASCII fallback |
| --- | --- | --- | --- | --- |
| User message, composer | `nf-md-account` | U+F0004 | `»` | `>` |
| Agent message | `nf-md-robot` | U+F06A9 | `◇` | `~` |
| Thought | `nf-md-head_lightbulb` | U+F1344 | `∴` | `:` |
| Question of the agent | `nf-md-chat_question` | U+F1738 | `?` | `?` |
| Permission request | `nf-md-shield_key` | U+F0BC4 | `⚑` | `!` |
| Tool kind `read` | `nf-md-file_document` | U+F0219 | `≡` | `r` |
| Tool kind `edit` | `nf-md-pencil` | U+F03EB | `✎` | `e` |
| Tool kind `delete` | `nf-md-delete` | U+F01B4 | `⌫` | `d` |
| Tool kind `move` | `nf-md-file_move` | U+F0AB9 | `⇄` | `m` |
| Tool kind `search` | `nf-md-magnify` | U+F0349 | `⌕` | `s` |
| Tool kind `execute` | `nf-md-console` | U+F018D | `▷` | `$` |
| Tool kind `fetch` | `nf-md-web` | U+F059F | `⇣` | `f` |
| Other tool kinds | `nf-md-wrench` | U+F05B7 | `•` | `t` |
| Group of tool calls | `nf-md-layers` | U+F0328 | `⊞` | `#` |
| Folded item | `nf-md-chevron_right` | U+F0142 | `▸` | `>` |
| Open item | `nf-md-chevron_down` | U+F0140 | `▾` | `v` |
| Send | `nf-md-send` | U+F048A | `⏎` | `<` |
| Status `pending` | `nf-md-circle_outline` | U+F0766 | `○` | `o` |
| Status `in progress` | `nf-md-loading` | U+F0772 | `●` | `*` |
| Status `completed` | `nf-md-check_circle` | U+F05E0 | `✓` | `+` |
| Status `failed` | `nf-md-close_circle` | U+F0159 | `✗` | `x` |
| Status `cancelled` | `nf-md-cancel` | U+F073A | `⊘` | `-` |
| Status `stopped` | `nf-md-stop_circle` | U+F0666 | `◌` | `.` |
| Status `paused` | `nf-md-pause_circle` | U+F03E5 | `‖` | `=` |

#### Rules of Thread

| Rule | Text |
| --- | --- |
| Structure | The transcript fills the screen above a one-row composer on `input_background` and a footer row. A user message is a bubble on `user_background`, right-aligned at column 77, with a grey user icon after it. Each other item starts at column 5, behind the agent avatar in column 2. A thought is a card on `thought_background`, as wide as its text. A run of tool calls is one row. A permission request or a question is a card with a grey border at the end of the thread. At 110 columns or more, the thread is a centred column of 80 columns. |
| Spacing | Text starts at column 5. One empty row separates two items. A bubble has one space of padding on each side. A card has one column of padding. |
| Motion | A new message fades in over 150 ms. The running icon turns while a tool call runs. A new card slides up by one row. With `ui.animations = false`, nothing fades, turns or slides. |
| Wording | Sentence case. A hint is a key and a verb: `Enter send`. The composer says `Message Claude Code`. |
| Colour | Jade only for the agent avatar, the active composer and the selected option. Text is near white on slate. The tool row is dim; its running tool is bright. |

#### Frames of Thread at 80 by 24

##### First screen

```text






  ◇  lott 0.1.0

     Claude Code is ready in ~/work/app.
     Ask for a change. Tool calls fold to one row; F3 selects and opens them.

      ?           keys
      Ctrl+P      commands
      @           attach a file
      !           shell
      Shift+Tab   mode






  »  Message Claude Code                                                     ⏎
  Enter send   ? keys   / commands                         default · opus · 0%
```

##### Transcript, tool calls folded

```text

                                                 fix the failing parser test  »

  ◇  The test fails because parse drops the last token. I will read the
     parser.

       ∴ Thought
       The test expects 4 tokens and gets 3. parse cuts the input one
       byte early, so walk never sees the last token. Read parse, then
       fix the slice.

     ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                             ✓ 4.3s

  ◇  The test passes now. The off-by-one was in parse: the slice cut the last
     byte.







  »  Message Claude Code                                                     ⏎
  Enter send   F3 select   ? keys                         default · opus · 12%
```

##### Transcript with a tool call and a diff: the run selected with F3 and opened with Enter

```text

                                                 fix the failing parser test  »

  ◇  The test fails because parse drops the last token. I will read the
     parser.

     ▸ ∴ Thought

▌    ▾ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                             ✓ 4.3s
▌      ✓ ≡ Read src/parser.rs                                             0.1s
▌      ✓ ⌕ Search walk( in src                                            0.1s
▌      ✓ ✎ Edit src/parser.rs · +1 −1                                     0.2s
▌          11 11   fn parse(s: &str) {
▌          12    -     let n = s.len() - 1;
▌             12 +     let n = s.len();
▌          13 13       walk(&s[..n])
▌      ✓ ▷ Run cargo test                                                 4.2s
▌          test result: ok. 128 passed; 0 failed

  ◇  The test passes now. The off-by-one was in parse: the slice cut the last
     byte.


  Enter fold   [ ] tool   q close                                  item 4 of 5
```

##### States of a tool row

```text
     One row for each run of tool calls, in each state

     Folded: the default
     ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                             ✓ 4.3s
     Running: the newest tool is bright
     ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                               ● 3s
       running 128 tests
     Waits for a permission answer
     ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                    ○ waits for you
     Failed: the error shows under it
     ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo clippy                  ✗ failed · 1.9s
       error: unused variable: `n`
         --> src/parser.rs:12:9
     Selected with F3: still folded
▌    ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                             ✓ 4.3s
     Opened with Enter
▌    ▾ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                             ✓ 4.3s
▌      ✓ ≡ Read src/parser.rs                                             0.1s
▌      ✓ ⌕ Search walk( in src                                            0.1s
▌      ✓ ✎ Edit src/parser.rs · +1 −1                                     0.2s
▌      ✓ ▷ Run cargo test                                                 4.2s



```

##### Composer with footer, in a busy turn

```text

                                                 fix the failing parser test  »

  ◇  The test fails because parse drops the last token. I will read the
     parser.

       ∴ Thought
       The test expects 4 tokens and gets 3. parse cuts the input one
       byte early, so walk never sees the last token. Read parse, then
       fix the slice.

     ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                               ● 3s
       running 128 tests

  ◇  ⠋ Working 8s

                                                   also update the changelog  »
                                                          queued · Alt+Up edit



  »  now add a test for the empty input, and one                             ⏎
     for a string with only spaces
  Enter queue   Ctrl+X send now   Esc interrupt              plan · opus · 12%
```

##### Permission dialog

```text

                                                 fix the failing parser test  »

  ◇  The test fails because parse drops the last token. I will read the
     parser.

     ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                    ○ waits for you

    ╭─ ⚑ Permission ───────────────────────────────────────────────── 1 of 1 ─╮
    │ Claude Code wants to edit src/parser.rs                                 │
    │                                                                         │
    │ 12    -     let n = s.len() - 1;                                        │
    │    12 +     let n = s.len();                                            │
    │                                                                         │
    │  y  Yes                                                                 │
    │  a  Yes, and allow edits this session                                   │
    │  n  No, and tell Claude what to do                                      │
    │                                                                         │
    ╰─────────────────────────────────────────────────────────────────────────╯



  »  Answer the request above                                                ⏎
  Enter answer   Ctrl+F full request   Esc interrupt
```

##### Question of the agent

```text

                                           add a test runner to the justfile  »

  ◇  The repository has two test tools. I need one answer before I write the
     recipe.

    ╭─ ? Question ─────────────────────────────────────────────────── 1 of 1 ─╮
    │ Test runner                                                             │
    │ Which command should the recipe run?                                    │
    │ The recipe runs it in CI too.                                           │
    │                                                                         │
    │ ( ) cargo test                                                          │
    │ (x) cargo nextest run                                                   │
    │ ( ) just test-all                                                       │
    │                                                                         │
    │  Submit    Decline                                                      │
    │                                                                         │
    ╰─────────────────────────────────────────────────────────────────────────╯




  »  Answer the question above                                               ⏎
  Space choose   Tab next   Enter submit   Esc cancel
```

##### Command palette

```text

                                                 fix the failing parser test  »
            ╭─ Commands ────────────────────────────────── 9 of 54 ─╮
  ◇  The tes│ »  ses                                                │he
     parser.│                                                       │
            │ Sessions                                              │
       ∴ Tho│ New session                                    Ctrl+N │
       The t│ Session list                                       F2 │
       byte │ Next session                                    Alt+. │n
       fix t│ Previous session                                Alt+, │
            │ Next session that waits for you                 Alt+W │
     ▸ ⌕ 2  │ Rename session                                        │   ✓ 4.3s
            │ Fork session                                          │
  ◇  The tes│ Close session                                         │the last
     byte.  │ Session options                                       │
            │                                                       │
            │                                                       │
            ╰───────────────────────────────────────────────────────╯




  »  Message Claude Code                                                     ⏎
  Enter run   ↑↓ move   Esc close
```

##### Help

```text

   ╭─ Keys ──────────────────────────────────────────────────────── F1 or ? ─╮»
   │                                                                         │
  ◇│  Prompt                              Sessions                           │
   │  Enter       Send or queue           Ctrl+N      New session            │
   │  Ctrl+X      Send now                F2          Session list           │
   │  Shift+Enter New line                Shift+Tab   Next mode              │
   │  Ctrl+G      Edit in the editor                                         │
   │                                      App                                │
   │  Transcript                          Ctrl+P      Commands               │
   │  F3          Select and open items   Esc         Close or interrupt     │
   │  Ctrl+O      Open or fold tool calls Ctrl+C      Clear, interrupt, quit │
   │  Alt+T       Show or fold thoughts                                      │
  ◇│  PageUp      Scroll up                                                  │
   │                                                                         │
   │                                                                         │
   │                                                                         │
   ╰─────────────────────────────────────────────────────────────────────────╯




  »  Message Claude Code                                                     ⏎
  ↑↓ scroll   Ctrl+P commands   Esc close
```

#### Transcript of Thread at 120 by 36

```text

                                                                              explain the parser  »

                      ◇  src/parser.rs has one entry point, parse, and one helper, walk.

                         ▸ ≡ 2                                                              ✓ 0.2s


                                                                     fix the failing parser test  »

                      ◇  The test fails because parse drops the last token. I will read the
                         parser.

                           ∴ Thought
                           The test expects 4 tokens and gets 3. parse cuts the input one
                           byte early, so walk never sees the last token. Read parse, then
                           fix the slice.

                         ▸ ⌕ 2  ✎ parser.rs +1 −1  ▷ cargo test                             ✓ 4.3s

                      ◇  The test passes now. The off-by-one was in parse: the slice cut the last
                         byte. I changed one line and ran the full suite: 128 tests pass.











                      »  Message Claude Code                                                     ⏎

                      Enter send   F3 select   ? keys                         default · opus · 12%
```

#### Fallbacks of Thread

With the Unicode fallback, the frames are the frames above.
At 16 colours, the canvas is the terminal background, the bubble and the composer are `bright_black`, and jade is `bright_green`. The cards keep their border. The column "16 colours" of the palette gives each value.

Permission dialog in ASCII:

```text

                                                 fix the failing parser test  >

  ~  The test fails because parse drops the last token. I will read the
     parser.

     > s 2  e parser.rs +1 -1  $ cargo test                    o waits for you

    +- ! Permission ------------------------------------------------- 1 of 1 -+
    | Claude Code wants to edit src/parser.rs                                 |
    |                                                                         |
    | 12    -     let n = s.len() - 1;                                        |
    |    12 +     let n = s.len();                                            |
    |                                                                         |
    |  y  Yes                                                                 |
    |  a  Yes, and allow edits this session                                   |
    |  n  No, and tell Claude what to do                                      |
    |                                                                         |
    +-------------------------------------------------------------------------+



  >  Answer the request above                                                <
  Enter answer   Ctrl+F full request   Esc interrupt
```

Transcript at 40 by 10:

```text
         fix the failing parser test  »

  ◇  The test passes now. The off-by-
     one was in parse.

     ▸ 4 tools +1 −1             ✓ 4.3s


  »  Message Claude Code             ⏎
  ? keys   F3 select                12%
```

#### Palette of Thread

| Swatch | Dark | Light | 16 colours | Roles | Lowest ratio, dark / light |
| --- | --- | --- | --- | --- | --- |
| `canvas` | `#121417` | `#fbfbfa` | `default` | `canvas_background` | 6.6 / 5.7 |
| `fg` | `#e7eaee` | `#1b1e22` | `default` | `text`, `agent`, `syntax_operator` | 7.1 / 12.0 |
| `strong` | `#ffffff` | `#0a0c0e` | `bright_white` | `user`, `selection_text` | 13.5 / 15.6 |
| `dim` | `#959ba4` | `#5c626a` | `white` | `text_dim`, `diff_context`, `mode_default`, `syntax_comment`, `syntax_punctuation`, `border`, `tool_text` | 4.9 / 5.1 |
| `thought` | `#bcc3ce` | `#495060` | `default` | `thought` | 9.6 / 7.3 |
| `jade` | `#3fd6a0` | `#0a7350` | `bright_green` | `accent`, `border_focus`, `avatar` | 7.3 / 4.7 |
| `bubble` | `#22262d` | `#eceef1` | `bright_black` | `user_background` | 15.2 / 16.9 |
| `thought_bg` | `#191c21` | `#f2f3f5` | `default` | `thought_background` | 6.1 / 5.3 |
| `card` | `#181b20` | `#ffffff` | `default` | `card_background` | 6.2 / 5.9 |
| `chip` | `#2a2f37` | `#e3e6ea` | `bright_black` | `chip_background` | 7.3 / 4.7 |
| `input` | `#1b1f24` | `#eff0f2` | `bright_black` | `input_background` | 5.9 / 5.1 |
| `green` | `#6fdc8c` | `#1a6e30` | `green` | `success` | 8.1 / 5.3 |
| `red` | `#ff7b72` | `#b42a2a` | `red` | `error` | 7.3 / 6.1 |
| `warn` | `#f2c46d` | `#7a5600` | `yellow` | `warning`, `mode_other` | 11.3 / 6.4 |
| `info` | `#79c0ff` | `#0b5cad` | `blue` | `info`, `link`, `syntax_function` | 8.9 / 6.0 |
| `sel_bg` | `#20302b` | `#d9f0e6` | `bright_black` | `selection_background` | 4.9 / 4.9 |
| `match_bg` | `#5a4a12` | `#f5df8a` | `yellow` | `match_background` | 7.2 / 12.6 |
| `match_cur_bg` | `#15573f` | `#a8e8cf` | `green` | `match_current_background` | 7.1 / 12.0 |
| `add` | `#8ef0a8` | `#17652e` | `green` | `diff_added` | 6.3 / 5.4 |
| `del` | `#ffa3a3` | `#a8242f` | `red` | `diff_removed` | 5.8 / 4.6 |
| `add_bg` | `#14301f` | `#e2f4e5` | `default` | `diff_added_background` | 10.3 / 6.2 |
| `del_bg` | `#3a1c22` | `#fbe5e7` | `default` | `diff_removed_background` | 8.0 / 5.9 |
| `add_word` | `#235438` | `#c0eac9` | `default` | `diff_added_word_background` | 6.3 / 5.4 |
| `del_word` | `#642833` | `#f5c5cc` | `default` | `diff_removed_word_background` | 5.8 / 4.6 |
| `code_bg` | `#181b20` | `#f1f2f4` | `default` | `code_background` | 6.2 / 5.5 |
| `kw` | `#d2a8ff` | `#6a3db2` | `magenta` | `syntax_keyword`, `shell` | 8.9 / 6.4 |
| `str` | `#a5d6ff` | `#0a4f8c` | `cyan` | `syntax_string` | 11.2 / 7.5 |
| `num` | `#f2c46d` | `#7a5100` | `yellow` | `syntax_number`, `syntax_constant` | 10.6 / 6.2 |
| `type` | `#7ee0c3` | `#00664a` | `cyan` | `syntax_type` | 11.0 / 6.3 |

Preview file: [`ui-identity/thread.ansi`](ui-identity/thread.ansi).

### Focus

**Principle:** one calm column; colour only where the user must act.
The screen is graphite. Amber shows only on a question, a permission request and the composer, so the eye goes there first.

**Signature:** one grey outline icon for each row in a gutter, three steps of grey for the user, the agent and the thoughts, and an amber band for each request.

#### Changes to Focus from round three

| Weak point in round three | Change in round four |
| --- | --- |
| A full-width rule with the time sat above each turn: many lines for a sleek look. | No rule in the transcript. The time sits at the right of the user row, and an empty row separates the turns. |
| Icon weight: each tool row had two icons, the status in the gutter and the kind before the title. | One icon for each row: the kind in the gutter. The status icon moved to the right, beside the time. |
| The agent text and the thought text had the same weight. | Three steps of grey: the user in bold white, the agent in near white, the thoughts in a lighter grey, the tools in dim grey. |
| The rule above the composer held the mode, the model and the context. | The rule is plain: amber when the composer has the keys. The mode, the model and the context moved to the right of the footer. |
| The waiting tool row and the permission band had no visual link. | The waiting row gets the same amber bar in column 0 as the band. |
| The group row said `Explored · 1 read · 1 search`. | It says `Explored 2 files`. |
| States of a tool row: round three showed only folded and opened. | The frame "States of a tool row" shows all six states. |

#### What makes Focus different

| Product | Difference |
| --- | --- |
| Claude Code | Claude Code colours its marks orange on each item. Focus has no brand colour on the transcript; amber shows only where the user must act. |
| Codex CLI | Codex CLI uses blue and a tinted user band. Focus is grey, with the user in bold white. |
| OpenCode | OpenCode draws a heavy `┃` beside each message. Focus has a gutter of grey icons and no rule beside the text. |
| Crush | Crush colours many parts in violet and pink. Focus is graphite. |
| Gemini CLI | Gemini CLI has a gradient and boxes around tool groups. Focus has no gradient and no box. |
| Amp | The survey found no primary source for the look of Amp. Focus follows the case of Amp for one strong default look. |
| Helix | Helix is violet. Focus has no hue except amber. |
| lazygit | lazygit uses the ANSI colours of the terminal. Focus paints its own graphite canvas. |

#### Differences of Focus from decision record 0008

| Topic in 0008 | 0008 | Focus |
| --- | --- | --- |
| Layout | One column: transcript, live area, composer, footer | The column stays, with a 3-column icon gutter. A hairline rule sits above the composer. |
| Detail | Compact by default. One key shows all detail. | Compact stays one row for each tool call, and a diff folds too. |
| Overlays | All other views are overlays. | The palette and the help open as sheets above the composer. The palette filter is in the composer row. |
| Permission requests | A dialog takes the keys until the user answers. | No change: the dialog takes the composer rows, as an amber band. |

#### Icons of Focus

| Meaning | Nerd Font icon | Code point | Unicode fallback | ASCII fallback |
| --- | --- | --- | --- | --- |
| User message, composer | `nf-cod-account` | U+EB99 | `»` | `>` |
| Agent message | `nf-cod-hubot` | U+EB08 | `◇` | `~` |
| Thought | `nf-cod-lightbulb` | U+EA61 | `∴` | `:` |
| Question of the agent | `nf-cod-question` | U+EB32 | `?` | `?` |
| Permission request | `nf-cod-shield` | U+EB53 | `⚑` | `!` |
| Tool kind `read` | `nf-cod-file` | U+EA7B | `≡` | `r` |
| Tool kind `edit` | `nf-cod-edit` | U+EA73 | `✎` | `e` |
| Tool kind `delete` | `nf-cod-trash` | U+EA81 | `⌫` | `d` |
| Tool kind `move` | `nf-cod-move` | U+EB22 | `⇄` | `m` |
| Tool kind `search` | `nf-cod-search` | U+EA6D | `⌕` | `s` |
| Tool kind `execute` | `nf-cod-terminal` | U+EA85 | `▷` | `$` |
| Tool kind `fetch` | `nf-cod-globe` | U+EB01 | `⇣` | `f` |
| Other tool kinds | `nf-cod-tools` | U+EB6D | `•` | `t` |
| Group of tool calls | `nf-cod-layers` | U+EBD2 | `⊞` | `#` |
| Folded item | `nf-cod-chevron_right` | U+EAB6 | `▸` | `>` |
| Open item | `nf-cod-chevron_down` | U+EAB4 | `▾` | `v` |
| Send | `nf-cod-send` | U+EC0F | `⏎` | `<` |
| Status `pending` | `nf-cod-circle_large` | U+EBB5 | `○` | `o` |
| Status `in progress` | `nf-cod-loading` | U+EB19 | `●` | `*` |
| Status `completed` | `nf-cod-check` | U+EAB2 | `✓` | `+` |
| Status `failed` | `nf-cod-error` | U+EA87 | `✗` | `x` |
| Status `cancelled` | `nf-cod-circle_slash` | U+EABD | `⊘` | `-` |
| Status `stopped` | `nf-cod-debug_stop` | U+EAD7 | `◌` | `.` |
| Status `paused` | `nf-cod-debug_pause` | U+EAD1 | `‖` | `=` |

#### Rules of Focus

| Rule | Text |
| --- | --- |
| Structure | Columns 0 to 2 are the gutter: one icon for each row. Text starts at column 4. A tool call is one dim row with its status and time on the right; a group of reads and searches is one row. A thought is italic text in the column. A permission request or a question is a band on `attention_background` with an amber bar in column 0, in the place of the composer. The composer sits under a hairline rule that is amber when it has the keys. |
| Spacing | Tool rows touch. One empty row separates two other items. Times and facts align on the right, at column 78. |
| Motion | The running icon turns. The amber bar of a new request fades in over 150 ms. Nothing else moves. With `ui.animations = false`, nothing moves. |
| Wording | Sentence case. A tool row is the title of the tool call and its facts, as the tool-calls spec states. A hint is a key and a verb. The composer says `Ask Claude Code`. |
| Colour | Four steps of grey: user, agent, thought, tool. Amber only for the composer, a question and a permission request. Green and red stay for the status and the diff. |

#### Frames of Focus at 80 by 24

##### First screen

```text




 ◇  lott 0.1.0
    Claude Code · ~/work/app

    Write a request. Answers, thoughts and questions come first;
    each tool call takes one row until you select it with F3.

    ? keys   Ctrl+P commands   @ files   ! shell   Shift+Tab mode










────────────────────────────────────────────────────────────────────────────────
 »  Ask Claude Code
 Enter send  ? keys  / commands                             default · opus · 0%
```

##### Transcript, tool calls folded

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte early,
    so walk never sees the last token. Read parse, then fix the slice.

 ⊞  Explored 2 files                                                     ✓ 0.2s
 ✎  Edit src/parser.rs · +1 −1                                           ✓ 0.2s
 ▷  Run cargo test                                                       ✓ 4.2s

 ◇  The test passes now. The off-by-one was in parse: the slice cut the last
    byte.







────────────────────────────────────────────────────────────────────────────────
 »  Ask Claude Code
 Enter send  F3 select  Alt+T thoughts  ? keys             default · opus · 12%
```

##### Transcript with a tool call and a diff: the edit selected with F3 and opened with Enter

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte early,
    so walk never sees the last token. Read parse, then fix the slice.

 ⊞  Explored 2 files                                                     ✓ 0.2s
▌✎  Edit src/parser.rs · +1 −1                                           ✓ 0.2s
▌   │ 11 11   fn parse(s: &str) {
▌   │ 12    -     let n = s.len() - 1;
▌   │    12 +     let n = s.len();
▌   │ 13 13       walk(&s[..n])
 ▷  Run cargo test                                                       ✓ 4.2s

 ◇  The test passes now. The off-by-one was in parse: the slice cut the last
    byte.





 Enter fold  [ ] tool  a all  q close                               item 5 of 7
```

##### States of a tool row

```text
    One row for each tool call, in each state

    Folded: the default
 ✎  Edit src/parser.rs · +1 −1                                           ✓ 0.2s
    Running: the title turns bright
 ▷  Run cargo test                                                         ● 3s
      running 128 tests
    Waits for a permission answer: the only amber row
▌✎  Edit src/parser.rs · +1 −1                                  ○ waits for you
    Failed: the error shows under it
 ▷  Run cargo clippy                                                     ✗ 1.9s
      error: unused variable: `n`
        --> src/parser.rs:12:9
    Selected with F3: still folded
▌✎  Edit src/parser.rs · +1 −1                                           ✓ 0.2s
    A group of reads and searches
 ⊞  Explored 2 files                                                     ✓ 0.2s
    Opened with Enter
▌✎  Edit src/parser.rs · +1 −1                                           ✓ 0.2s
▌   │ 12    -     let n = s.len() - 1;
▌   │    12 +     let n = s.len();



```

##### Composer with footer, in a busy turn

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte early,
    so walk never sees the last token. Read parse, then fix the slice.

 ⊞  Explored 2 files                                                     ✓ 0.2s
 ✎  Edit src/parser.rs · +1 −1                                           ✓ 0.2s
 ▷  Run cargo test                                                         ● 3s
      running 128 tests






 ⠋  Working 8s
    queued 1 · also update the changelog · Alt+Up edit
────────────────────────────────────────────────────────────────────────────────
 »  now add a test for the empty input, and one
    for a string with only spaces
 Enter queue  Ctrl+X send now  Esc interrupt                  plan · opus · 12%
```

##### Permission dialog

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte early,
    so walk never sees the last token. Read parse, then fix the slice.

 ⊞  Explored 2 files                                                     ✓ 0.2s
▌✎  Edit src/parser.rs · +1 −1                                  ○ waits for you




▌⚑  Permission · Edit src/parser.rs                                      1 of 1
▌   Claude Code asks to change one line.
▌
▌   12    -     let n = s.len() - 1;
▌      12 +     let n = s.len();
▌
▌   y  Yes
▌   a  Yes, and allow edits this session
▌   n  No, and tell Claude what to do
 Enter answer  Ctrl+F full request  Esc interrupt
```

##### Question of the agent

```text

 »  add a test runner to the justfile                                     14:10

 ◇  The repository has two test tools. I need one answer before I write the
    recipe.






▌?  Question from Claude Code                                            1 of 1
▌
▌   Test runner
▌   Which command should the recipe run?
▌   The recipe runs it in CI too.
▌
▌   ( ) cargo test
▌   (x) cargo nextest run
▌   ( ) just test-all
▌
▌   Submit    Decline
▌
 Space choose  Tab next  Enter submit  Esc cancel
```

##### Command palette

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte early,
    so walk never sees the last token. Read parse, then fix the slice.

 ⊞  Explored 2 files                                                     ✓ 0.2s
── Commands ───────────────────────────────────────────────────────── 9 of 54 ──
    Sessions
▌   New session                                            session.new   Ctrl+N
    Session list                                          session.list       F2
    Next session                                          session.next    Alt+.
    Previous session                                  session.previous    Alt+,
    Next session that waits for you               session.next_waiting    Alt+W
    Rename session                                      session.rename
    Fork session                                          session.fork
    Close session                                        session.close
    Session options                                     session.config

────────────────────────────────────────────────────────────────────────────────
 »  ses
 Enter run  ↑↓ move  Esc close
```

##### Help

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.
── Keys ───────────────────────────────────────────────────────────── F1 or ? ──

    Prompt                                Sessions
    Enter        Send or queue            Ctrl+N       New session
    Ctrl+X       Send now                 F2           Session list
    Shift+Enter  New line                 Shift+Tab    Next mode
    Ctrl+G       Edit in the editor
                                          App
    Transcript                            Ctrl+P       Commands
    F3           Select and open items    Esc          Close or interrupt
    Ctrl+O       Open or fold tool calls  Ctrl+C       Clear, interrupt, quit
    Alt+T        Show or fold thoughts
    PageUp       Scroll up




────────────────────────────────────────────────────────────────────────────────
 »  Ask Claude Code
 ↑↓ scroll  Ctrl+P commands  Esc close
```

#### Transcript of Focus at 120 by 36

```text

 »  explain the parser                                                                                            13:51

 ◇  src/parser.rs has one entry point, parse, and one helper, walk.
 ⊞  Explored 2 files                                                                                             ✓ 0.2s


 »  fix the failing parser test                                                                                   14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte early, so walk never sees the last token.
    Read parse, then fix the slice.

 ⊞  Explored 2 files                                                                                             ✓ 0.2s
 ✎  Edit src/parser.rs · +1 −1                                                                                   ✓ 0.2s
 ▷  Run cargo test                                                                                               ✓ 4.2s

 ◇  The test passes now. The off-by-one was in parse: the slice cut the last byte. I changed one line and ran the
    full suite: 128 tests pass.













────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
 »  Ask Claude Code
 Enter send  F3 select  Alt+T thoughts  ? keys                                                     default · opus · 12%
```

#### Fallbacks of Focus

With the Unicode fallback, the frames are the frames above.
At 16 colours, the canvas is the terminal background and amber is `yellow`. Focus loses almost nothing, because it is grey. The column "16 colours" of the palette gives each value.

Permission dialog in ASCII:

```text

 >  fix the failing parser test                                           14:02

 ~  The test fails because parse drops the last token. I will read the parser.

 :  The test expects 4 tokens and gets 3. parse cuts the input one byte early,
    so walk never sees the last token. Read parse, then fix the slice.

 #  Explored 2 files                                                     + 0.2s
|e  Edit src/parser.rs - +1 -1                                  o waits for you




|!  Permission - Edit src/parser.rs                                      1 of 1
|   Claude Code asks to change one line.
|
|   12    -     let n = s.len() - 1;
|      12 +     let n = s.len();
|
|   y  Yes
|   a  Yes, and allow edits this session
|   n  No, and tell Claude what to do
 Enter answer  Ctrl+F full request  Esc interrupt
```

Transcript at 40 by 10:

```text
 »  fix the failing parser test

 ⊞  Explored 2 files             ✓ 0.2s
 ✎  Edit parser.rs · +1 −1       ✓ 0.2s
 ▷  Run cargo test               ✓ 4.2s
 ◇  The test passes now. The off-by-
    one was in parse.
────────────────────────────────────────
 »  Ask Claude Code
 ? keys  F3 select                  12%
```

#### Palette of Focus

| Swatch | Dark | Light | 16 colours | Roles | Lowest ratio, dark / light |
| --- | --- | --- | --- | --- | --- |
| `canvas` | `#111112` | `#ffffff` | `default` | `canvas_background`, `user_background` | 5.8 / 6.3 |
| `fg` | `#e2e2e2` | `#1c1c1c` | `default` | `text`, `agent`, `syntax_operator` | 6.1 / 12.0 |
| `strong` | `#ffffff` | `#000000` | `bright_white` | `user`, `selection_text` | 15.7 / 17.8 |
| `thought` | `#bababa` | `#404040` | `default` | `thought` | 9.7 / 10.4 |
| `dim` | `#8f8f8f` | `#5f5f5f` | `white` | `text_dim`, `diff_context`, `mode_default`, `syntax_comment`, `syntax_punctuation`, `border`, `gutter`, `tool_text` | 4.9 / 5.4 |
| `amber` | `#ffb02e` | `#8a5300` | `yellow` | `accent`, `border_focus`, `attention`, `warning`, `mode_other` | 8.6 / 5.4 |
| `attn_bg` | `#211a0e` | `#fff5e3` | `default` | `attention_background` | 5.3 / 5.9 |
| `sel_bg` | `#232323` | `#ececec` | `bright_black` | `selection_background` | 4.9 / 5.4 |
| `green` | `#8fcf9b` | `#2f6b3a` | `green` | `success` | 8.7 / 5.4 |
| `red` | `#f08a8a` | `#a33333` | `red` | `error` | 7.8 / 6.8 |
| `info` | `#9cc3e6` | `#2d5f8a` | `blue` | `info`, `link`, `syntax_function` | 9.5 / 6.1 |
| `match_bg` | `#4f4318` | `#f5e3a3` | `yellow` | `match_background` | 7.5 / 13.3 |
| `match_cur_bg` | `#6b4c0c` | `#ffd27a` | `yellow` | `match_current_background` | 6.1 / 12.0 |
| `add` | `#9fd8aa` | `#22633a` | `green` | `diff_added` | 6.5 / 5.6 |
| `del` | `#f0a0a0` | `#9b2c2c` | `red` | `diff_removed` | 6.3 / 5.3 |
| `add_bg` | `#16261b` | `#eaf5ed` | `default` | `diff_added_background` | 9.7 / 6.4 |
| `del_bg` | `#2d1919` | `#fbecec` | `default` | `diff_removed_background` | 8.1 / 6.6 |
| `add_word` | `#244530` | `#cde9d4` | `default` | `diff_added_word_background` | 6.5 / 5.6 |
| `del_word` | `#4d2626` | `#f3d0d0` | `default` | `diff_removed_word_background` | 6.3 / 5.3 |
| `code_bg` | `#191919` | `#f4f4f4` | `default` | `code_background` | 5.4 / 5.8 |
| `kw` | `#d0d0d0` | `#2a2a2a` | `default` | `syntax_keyword`, `shell` | 11.4 / 13.1 |
| `str` | `#b7cfa4` | `#3d6128` | `green` | `syntax_string` | 10.4 / 6.5 |
| `num` | `#e0c08a` | `#6e5220` | `yellow` | `syntax_number`, `syntax_constant` | 10.1 / 6.6 |
| `type` | `#a8c8d8` | `#2f5869` | `cyan` | `syntax_type` | 10.0 / 7.0 |

Preview file: [`ui-identity/focus.ansi`](ui-identity/focus.ansi).

### Duet

**Principle:** a conversation on one calm column.
Duet takes the conversation of Thread and the calm column of Focus. Jade means the agent and the composer. Amber means a request.

**Signature:** the user message on a plane as wide as its text, a jade agent icon, a thought card, one row in words for each run of tool calls, and an amber band in the flow for each request.

#### Parts of Duet from each parent

| Part | From | Form in Duet |
| --- | --- | --- |
| The user message on its own plane | Thread | The plane stays as wide as the text, but on the left, in the text column, so the eye reads one column. |
| The jade agent avatar | Thread | Jade marks the agent icon in the gutter and the active composer. |
| The thought card | Thread | A tinted card as wide as its text, on the text column. |
| One row for each run of tool calls | Thread | The row is in words, as in round three of Thread, with one group icon in the gutter. |
| Requests in the flow of the conversation | Thread | The request sits under the tool row that asks, and the composer stays below it. |
| One left column with an icon gutter | Focus | Columns 0 to 2 hold one icon for each row. Text starts at column 4. |
| Graphite greys and amber for requests | Focus | Amber shows only on a question, a permission request and the row that waits. |
| A band with an amber bar in column 0 | Focus | The request is a band, not a bordered card. |
| A hairline rule above the composer | Focus | The rule is jade when the composer has the keys. |
| Opened tool calls behind a hairline | Focus | The rows of a run open behind `│`. |
| The palette and the help as sheets | Focus | Sheets open above the composer. |
| Icons | New | Material Design outline icons: lighter than the filled icons of Thread, rounder than the Codicons of Focus. |

#### What makes Duet different

| Product | Difference |
| --- | --- |
| Claude Code | Claude Code marks each item with an orange `⏺`. Duet uses a grey icon gutter, a jade agent icon and one row in words for each run of tool calls. |
| Codex CLI | Codex CLI puts the user on a full-width tinted band. Duet's user plane is only as wide as the text. |
| OpenCode | OpenCode draws a heavy `┃` beside each message. Duet draws no rule beside the text. |
| Crush | Crush uses violet and pink and a side panel. Duet uses graphite, jade and amber, with no panel. |
| Gemini CLI | Gemini CLI boxes tool groups. Duet folds a run into one row with no box. |
| Amp | The survey found no primary source for the look of Amp. Duet follows the case of Amp for one strong default look. |
| Helix | Helix is violet. Duet is graphite with jade and amber. |
| lazygit | lazygit uses ANSI colours and boxed panels. Duet paints its own canvas and has no panel. |

#### Differences of Duet from decision record 0008

| Topic in 0008 | 0008 | Duet |
| --- | --- | --- |
| Layout | One column: transcript, live area, composer, footer | The column stays, with a 3-column icon gutter and a hairline rule above the composer. |
| Detail | Compact by default. One key shows all detail. | Compact folds more: all tool calls between two messages fold into one row. `Ctrl+O` still shows all. |
| Permission requests | A dialog takes the keys until the user answers. | The dialog is an amber band in the flow, under the row that waits, and takes the keys. The composer row stays, dim, with `Answer the request above`. |
| Overlays | All other views are overlays. | The palette and the help open as sheets above the composer. |

#### Icons of Duet

| Meaning | Nerd Font icon | Code point | Unicode fallback | ASCII fallback |
| --- | --- | --- | --- | --- |
| User message, composer | `nf-md-account_outline` | U+F0013 | `»` | `>` |
| Agent message | `nf-md-robot_outline` | U+F167A | `◇` | `~` |
| Thought | `nf-md-head_lightbulb_outline` | U+F1345 | `∴` | `:` |
| Question of the agent | `nf-md-chat_question_outline` | U+F1739 | `?` | `?` |
| Permission request | `nf-md-shield_key_outline` | U+F0BC5 | `⚑` | `!` |
| Tool kind `read` | `nf-md-file_document_outline` | U+F09EE | `≡` | `r` |
| Tool kind `edit` | `nf-md-pencil_outline` | U+F0CB6 | `✎` | `e` |
| Tool kind `delete` | `nf-md-delete_outline` | U+F09E7 | `⌫` | `d` |
| Tool kind `move` | `nf-md-file_move_outline` | U+F1031 | `⇄` | `m` |
| Tool kind `search` | `nf-md-text_search` | U+F13B8 | `⌕` | `s` |
| Tool kind `execute` | `nf-md-console_line` | U+F07B7 | `▷` | `$` |
| Tool kind `fetch` | `nf-md-web` | U+F059F | `⇣` | `f` |
| Other tool kinds | `nf-md-wrench_outline` | U+F0BE0 | `•` | `t` |
| Group of tool calls | `nf-md-layers_outline` | U+F09FE | `⊞` | `#` |
| Folded item | `nf-md-chevron_right` | U+F0142 | `▸` | `>` |
| Open item | `nf-md-chevron_down` | U+F0140 | `▾` | `v` |
| Send | `nf-md-send_outline` | U+F1165 | `⏎` | `<` |
| Status `pending` | `nf-md-circle_outline` | U+F0766 | `○` | `o` |
| Status `in progress` | `nf-md-loading` | U+F0772 | `●` | `*` |
| Status `completed` | `nf-md-check_circle_outline` | U+F05E1 | `✓` | `+` |
| Status `failed` | `nf-md-close_circle_outline` | U+F015A | `✗` | `x` |
| Status `cancelled` | `nf-md-cancel` | U+F073A | `⊘` | `-` |
| Status `stopped` | `nf-md-stop_circle_outline` | U+F0667 | `◌` | `.` |
| Status `paused` | `nf-md-pause_circle_outline` | U+F03E6 | `‖` | `=` |

#### Rules of Duet

| Rule | Text |
| --- | --- |
| Structure | Columns 0 to 2 are the gutter. Text starts at column 4. A user message is a plane on `user_background`, as wide as its text, with its time on the right. A thought is a card on `thought_background`. A run of tool calls is one row in words. A permission request or a question is a band on `attention_background` with an amber bar in column 0, in the flow. The composer sits under a hairline rule, with the send icon on the right. |
| Spacing | One empty row separates two items. The rows of an opened run touch. Times and facts align on the right, at column 78. |
| Motion | A new message fades in over 150 ms. The running icon turns. The amber bar of a new request fades in over 150 ms. With `ui.animations = false`, nothing moves. |
| Wording | Sentence case. The run row is a list of past verbs: `explored 2 files`, `edited parser.rs`, `ran cargo test`; the running tool uses the present: `runs cargo test`. A hint is a key and a verb. The composer says `Message Claude Code`. |
| Colour | Graphite greys in four steps. Jade only for the agent icon, the active composer and the selection bar of an opened run. Amber only for a request and the row that waits. |

#### Frames of Duet at 80 by 24

##### First screen

```text





 ◇  lott 0.1.0  ·  Claude Code  ·  ~/work/app

    Write a request. The conversation comes first; each run of tool
    calls takes one row until you select it with F3.

    ? keys   Ctrl+P commands   @ files   ! shell   Shift+Tab mode










────────────────────────────────────────────────────────────────────────────────
 »  Message Claude Code                                                       ⏎
 Enter send  ? keys  / commands                             default · opus · 0%
```

##### Transcript, tool calls folded

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte
    early, so walk never sees the last token. Read parse, then fix the
    slice.

 ⊞  explored 2 files · edited parser.rs +1 −1 · ran cargo test           ✓ 4.3s

 ◇  The test passes now. The off-by-one was in parse: the slice cut the last
    byte.








────────────────────────────────────────────────────────────────────────────────
 »  Message Claude Code                                                       ⏎
 Enter send  F3 select  Alt+T thoughts  ? keys             default · opus · 12%
```

##### Transcript with a tool call and a diff: the run selected with F3 and opened with Enter

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  Thought · folded

▌▾  explored 2 files · edited parser.rs +1 −1 · ran cargo test           ✓ 4.3s
▌   │ ≡ Read src/parser.rs                                               ✓ 0.1s
▌   │ ⌕ Search walk( in src                                              ✓ 0.1s
▌   │ ✎ Edit src/parser.rs · +1 −1                                       ✓ 0.2s
▌   │   11 11   fn parse(s: &str) {
▌   │   12    -     let n = s.len() - 1;
▌   │      12 +     let n = s.len();
▌   │   13 13       walk(&s[..n])
▌   │ ▷ Run cargo test                                                   ✓ 4.2s

 ◇  The test passes now. The off-by-one was in parse: the slice cut the last
    byte.




 Enter fold  [ ] tool  a all  q close                               item 4 of 5
```

##### States of a tool row

```text
    One row for each run of tool calls, in each state

    Folded: the default
 ⊞  explored 2 files · edited parser.rs +1 −1 · ran cargo test           ✓ 4.3s
    Running: the newest tool is bright
 ⊞  explored 2 files · edited parser.rs +1 −1 · runs cargo test            ● 3s
      running 128 tests
    Waits for a permission answer: the only amber row
▌⊞  explored 2 files · edited parser.rs +1 −1 · ran cargo test  ○ waits for you
    Failed: the error shows under it
 ⊞  explored 2 files · edited parser.rs +1 −1 · ran cargo clippy         ✗ 1.9s
      error: unused variable: `n`
        --> src/parser.rs:12:9
    Selected with F3: still folded
▌⊞  explored 2 files · edited parser.rs +1 −1 · ran cargo test           ✓ 4.3s
    Opened with Enter
▌▾  explored 2 files · edited parser.rs +1 −1 · ran cargo test           ✓ 4.3s
▌   │ ≡ Read src/parser.rs                                               ✓ 0.1s
▌   │ ⌕ Search walk( in src                                              ✓ 0.1s
▌   │ ✎ Edit src/parser.rs · +1 −1                                       ✓ 0.2s
▌   │ ▷ Run cargo test                                                   ✓ 4.2s



```

##### Composer with footer, in a busy turn

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte
    early, so walk never sees the last token. Read parse, then fix the
    slice.

 ⊞  explored 2 files · edited parser.rs +1 −1 · runs cargo test            ● 3s
      running 128 tests






 ⠋  Working 8s

 »  also update the changelog                              queued · Alt+Up edit
────────────────────────────────────────────────────────────────────────────────
 »  now add a test for the empty input, and one                               ⏎
    for a string with only spaces
 Enter queue  Ctrl+X send now  Esc interrupt                  plan · opus · 12%
```

##### Permission dialog

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte
    early, so walk never sees the last token. Read parse, then fix the
    slice.

▌⊞  explored 2 files · edited parser.rs +1 −1 · ran cargo test  ○ waits for you

▌⚑  Permission · Edit src/parser.rs                                      1 of 1
▌   Claude Code asks to change one line.
▌
▌   12    -     let n = s.len() - 1;
▌      12 +     let n = s.len();
▌
▌   y  Yes
▌   a  Yes, and allow edits this session
▌   n  No, and tell Claude what to do
▌
────────────────────────────────────────────────────────────────────────────────
 »  Answer the request above                                                  ⏎
 Enter answer  Ctrl+F full request  Esc interrupt
```

##### Question of the agent

```text

 »  add a test runner to the justfile                                     14:10

 ◇  The repository has two test tools. I need one answer before I write the
    recipe.

▌?  Question from Claude Code                                            1 of 1
▌
▌   Test runner
▌   Which command should the recipe run?
▌   The recipe runs it in CI too.
▌
▌   ( ) cargo test
▌   (x) cargo nextest run
▌   ( ) just test-all
▌
▌   Submit    Decline




────────────────────────────────────────────────────────────────────────────────
 »  Answer the question above                                                 ⏎
 Space choose  Tab next  Enter submit  Esc cancel
```

##### Command palette

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte
    early, so walk never sees the last token. Read parse, then fix the
    slice.

── Commands ───────────────────────────────────────────────────────── 9 of 54 ──
    Sessions
▌   New session                                            session.new   Ctrl+N
    Session list                                          session.list       F2
    Next session                                          session.next    Alt+.
    Previous session                                  session.previous    Alt+,
    Next session that waits for you               session.next_waiting    Alt+W
    Rename session                                      session.rename
    Fork session                                          session.fork
    Close session                                        session.close
    Session options                                     session.config

────────────────────────────────────────────────────────────────────────────────
 »  ses                                                                       ⏎
 Enter run  ↑↓ move  Esc close
```

##### Help

```text

 »  fix the failing parser test                                           14:02

 ◇  The test fails because parse drops the last token. I will read the parser.
── Keys ───────────────────────────────────────────────────────────── F1 or ? ──

    Prompt                                Sessions
    Enter        Send or queue            Ctrl+N       New session
    Ctrl+X       Send now                 F2           Session list
    Shift+Enter  New line                 Shift+Tab    Next mode
    Ctrl+G       Edit in the editor
                                          App
    Transcript                            Ctrl+P       Commands
    F3           Select and open items    Esc          Close or interrupt
    Ctrl+O       Open or fold tool calls  Ctrl+C       Clear, interrupt, quit
    Alt+T        Show or fold thoughts
    PageUp       Scroll up




────────────────────────────────────────────────────────────────────────────────
 »  Message Claude Code                                                       ⏎
 ↑↓ scroll  Ctrl+P commands  Esc close
```

#### Transcript of Duet at 120 by 36

```text

 »  explain the parser                                                                                            13:51

 ◇  src/parser.rs has one entry point, parse, and one helper, walk.
 ⊞  explored 2 files                                                                                             ✓ 0.2s


 »  fix the failing parser test                                                                                   14:02

 ◇  The test fails because parse drops the last token. I will read the parser.

 ∴  The test expects 4 tokens and gets 3. parse cuts the input one byte early, so walk never sees the
    last token. Read parse, then fix the slice.

 ⊞  explored 2 files · edited parser.rs +1 −1 · ran cargo test                                                   ✓ 4.3s

 ◇  The test passes now. The off-by-one was in parse: the slice cut the last byte. I changed one line and ran the
    full suite: 128 tests pass.















────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
 »  Message Claude Code                                                                                               ⏎
 Enter send  F3 select  Alt+T thoughts  ? keys                                                     default · opus · 12%
```

#### Fallbacks of Duet

With the Unicode fallback, the frames are the frames above.
At 16 colours, the canvas is the terminal background, the user plane is `bright_black`, jade is `bright_green` and amber is `yellow`. The column "16 colours" of the palette gives each value.

Permission dialog in ASCII:

```text

 >  fix the failing parser test                                           14:02

 ~  The test fails because parse drops the last token. I will read the parser.

 :  The test expects 4 tokens and gets 3. parse cuts the input one byte
    early, so walk never sees the last token. Read parse, then fix the
    slice.

|#  explored 2 files - edited parser.rs +1 -1 - ran cargo test  o waits for you

|!  Permission - Edit src/parser.rs                                      1 of 1
|   Claude Code asks to change one line.
|
|   12    -     let n = s.len() - 1;
|      12 +     let n = s.len();
|
|   y  Yes
|   a  Yes, and allow edits this session
|   n  No, and tell Claude what to do
|
--------------------------------------------------------------------------------
 >  Answer the request above                                                  <
 Enter answer  Ctrl+F full request  Esc interrupt
```

Transcript at 40 by 10:

```text
 »  fix the failing parser test

 ◇  The test passes now. The off-by-
    one was in parse.

 ⊞  4 tool calls +1 −1           ✓ 4.3s

────────────────────────────────────────
 »  Message Claude Code
 ? keys  F3 select                  12%
```

#### Palette of Duet

| Swatch | Dark | Light | 16 colours | Roles | Lowest ratio, dark / light |
| --- | --- | --- | --- | --- | --- |
| `canvas` | `#111214` | `#fcfcfb` | `default` | `canvas_background` | 6.2 / 5.7 |
| `fg` | `#e4e6e9` | `#1b1d20` | `default` | `text`, `agent`, `syntax_operator` | 6.8 / 12.2 |
| `strong` | `#ffffff` | `#000000` | `bright_white` | `user`, `selection_text` | 15.0 / 17.6 |
| `thought` | `#bcc1c8` | `#454a52` | `default` | `thought` | 9.7 / 8.1 |
| `dim` | `#90959d` | `#5e636b` | `white` | `text_dim`, `diff_context`, `mode_default`, `syntax_comment`, `syntax_punctuation`, `border`, `gutter`, `tool_text` | 5.0 / 5.1 |
| `jade` | `#3fd6a0` | `#0a7350` | `bright_green` | `accent`, `border_focus`, `avatar` | 10.1 / 5.7 |
| `amber` | `#ffb02e` | `#8a5300` | `yellow` | `attention`, `warning`, `mode_other` | 8.2 / 5.3 |
| `user_bg` | `#1f2227` | `#eef0f2` | `bright_black` | `user_background` | 16.0 / 18.4 |
| `thought_bg` | `#18191c` | `#f3f4f5` | `default` | `thought_background` | 9.7 / 8.1 |
| `attn_bg` | `#201a10` | `#fff5e3` | `default` | `attention_background` | 5.7 / 5.6 |
| `sel_bg` | `#24272c` | `#e9ebee` | `bright_black` | `selection_background` | 5.0 / 5.1 |
| `green` | `#7fd896` | `#1d6b35` | `green` | `success` | 8.7 / 5.5 |
| `red` | `#f58a84` | `#a8302b` | `red` | `error` | 7.9 / 6.6 |
| `info` | `#8fc0ef` | `#235f96` | `blue` | `info`, `link`, `syntax_function` | 9.2 / 6.1 |
| `match_bg` | `#4f4318` | `#f5e3a3` | `yellow` | `match_background` | 7.8 / 13.2 |
| `match_cur_bg` | `#15573f` | `#a8e8cf` | `green` | `match_current_background` | 6.8 / 12.2 |
| `add` | `#9ae0ad` | `#1f6436` | `green` | `diff_added` | 6.5 / 5.5 |
| `del` | `#f5a3a3` | `#9b2a2e` | `red` | `diff_removed` | 6.1 / 5.3 |
| `add_bg` | `#15281d` | `#e7f4ea` | `default` | `diff_added_background` | 10.1 / 6.3 |
| `del_bg` | `#2f1a1c` | `#fbeaea` | `default` | `diff_removed_background` | 8.3 / 6.5 |
| `add_word` | `#234a32` | `#c9e9d1` | `default` | `diff_added_word_background` | 6.5 / 5.5 |
| `del_word` | `#552a2d` | `#f3cfd0` | `default` | `diff_removed_word_background` | 6.1 / 5.3 |
| `code_bg` | `#18191c` | `#f3f4f5` | `default` | `code_background` | 5.8 / 5.5 |
| `kw` | `#c9b2f5` | `#5e3fa3` | `magenta` | `syntax_keyword`, `shell` | 9.4 / 7.0 |
| `str` | `#a9d6a0` | `#2d6a1b` | `green` | `syntax_string` | 10.7 / 6.0 |
| `num` | `#e9c48a` | `#6e5220` | `yellow` | `syntax_number`, `syntax_constant` | 10.7 / 6.6 |
| `type` | `#8fd9c4` | `#0d6650` | `cyan` | `syntax_type` | 10.8 / 6.3 |

Preview file: [`ui-identity/duet.ansi`](ui-identity/duet.ansi).

## Comparison

| Topic | Thread | Focus | Duet |
| --- | --- | --- | --- |
| Weight of the conversation | Highest: bubbles and the avatar | High: bold user, bright agent text, grey chrome | High: user plane, jade agent, thought card |
| Weight of a permission request or a question | High: a card in the thread | High: the only colour on the screen | High: an amber band in the flow |
| Rows of a folded run of 4 tool calls | 1 | 3: a group row and 2 rows | 1 |
| Transcript rows at 80 by 24 | 22 | 21 | 21 |
| Text columns | Two: the bubbles on the right, the rest at column 5 | One, at column 4 | One, at column 4 |
| Accent hues | Jade | Amber | Jade and amber |
| 16 colours | Bubbles and cards stay | Almost all stays | Planes and bands stay |
| Copy with the terminal selection | Bubbles bring leading spaces | Clean, with the gutter icons | Clean, with the gutter icons |
| Risk | Right-aligned bubbles use width on narrow screens. | Grey can read as plain, as in round one. | A hybrid can lose the strongest mark of each parent. |

## Recommendation

Select **Duet**.

Reasons:

1. It keeps what made Thread strong: the user message on its own plane, the jade agent, the thought card, one row for each run of tool calls, and requests in the flow.
2. It keeps what made Focus strong: one text column, a grey icon gutter, calm greys and amber only for requests.
3. One text column reads faster and copies clean text. Thread's right-aligned bubbles bring leading spaces and use width at 40 columns.
4. A run of tool calls takes one row. Focus takes one row for each tool call.
5. Each hue has one meaning: jade is the conversation, amber is a request.

The strongest case against Duet:

- Thread is the most distinct of the three. No surveyed product puts the user on the right, and Duet gives that up.
- Focus is the calmest and loses least at 16 colours. Duet adds a second hue.
- A hybrid can read as a compromise. If the user liked one parent for one mark, that parent is the better choice.

Confidence: medium. The evidence covers the code, the specs, six products, the terminal sources and the rendered frames. It does not include a test with users or real terminals.

What would change the recommendation:

- The user wants the conversation to read as a chat. Then Thread is first.
- The user wants the least colour and the most density. Then Focus is first.

## Method

- The contrast ratio is the ratio of WCAG 2.2, as the [themes spec](../../openspec/specs/themes/spec.md#requirement-contrast) asks.
- The reference background of each direction is its own canvas, in its dark and its light variant.
- The check covers each pair of the contrast pair table of the themes spec, and each pair of text colour and background colour that a frame draws.
- Each palette passes in its dark and its light variant. The palette tables give the lowest ratio of each swatch.
- The icon code points come from `glyphnames.json` of Nerd Fonts 3.5.1.
- A script outside the repository made the frames, the preview files and the contrast check. The page and the preview files are its output.
- Headless Chrome drew the frames with JetBrains Mono Nerd Font, to check the look by eye.

What this page did not check:

- How the palettes look with each colour-vision deficiency. The colour-blind themes stay as they are.
- The 256-colour depth. At that depth, `lott` uses the nearest palette colour, as the themes spec states.
- Real terminals. The preview files are only cells. Font, line height, icon width and the terminal palette change the look.
- The XTVERSION reply of Ghostty, kitty and WezTerm. The sources did not confirm it, so the detection uses the environment only.

## Selected direction

- Direction: **Duet**. See [Duet](#duet).
- Round: four.
- Date: 2026-12-07
- Changes that the user asked for: none.

The spec task takes Duet as this page shows it. These sections hold its input:

| Input | Section |
| --- | --- |
| Dark and light palette, with the 16-colour value, the roles and the contrast ratio of each swatch | [Palette of Duet](#palette-of-duet) |
| Icon set: meaning, Nerd Font icon, code point, Unicode fallback, ASCII fallback | [Icons of Duet](#icons-of-duet) |
| Rules for structure, spacing, motion, wording and colour | [Rules of Duet](#rules-of-duet) |
| Differences from decision record 0008 | [Differences of Duet from decision record 0008](#differences-of-duet-from-decision-record-0008) |
| Parts from Thread and from Focus | [Parts of Duet from each parent](#parts-of-duet-from-each-parent) |
| States of a tool row | [Tool row states](#tool-row-states), and the frame "States of a tool row" in [Frames of Duet at 80 by 24](#frames-of-duet-at-80-by-24) |
| Terminals that bundle the Nerd Font symbols, and how `lott` detects each one | [Terminals that bundle the Nerd Font symbols](#terminals-that-bundle-the-nerd-font-symbols) |
| The `ui.icons` setting, the fallback order and the width of an icon | [Rule for `lott`](#rule-for-lott) |
| Changes to the tool-calls spec and the themes spec | [Changes to the present specs](#changes-to-the-present-specs) |
| Frames: 80 by 24, 120 by 36, 40 by 10, ASCII and 16 colours | [Frames of Duet at 80 by 24](#frames-of-duet-at-80-by-24), [Transcript of Duet at 120 by 36](#transcript-of-duet-at-120-by-36), [Fallbacks of Duet](#fallbacks-of-duet), and the preview file [`ui-identity/duet.ansi`](ui-identity/duet.ansi) |

The spec task must also do these items:

- Add a decision record that replaces the colour row of [0009](../decisions/0009-scope-of-the-first-tui.md). Duet becomes the default theme on truecolor terminals.
- Add a decision record for the changes to [0008](../decisions/0008-shape-of-the-tui.md): one row for each run of tool calls, and requests in the flow with the composer in view.
- Change the fixed-theme rule of the themes spec, so that `lott` selects the dark or the light variant of Duet from the background.
- Keep the parts that the three directions share. See [The three directions](#the-three-directions).
