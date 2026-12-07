# UI identity of lott

- Date: 2026-12-07
- Use: input for the spec task that gives `lott` a signature look. That task reads the section [Selected direction](#selected-direction).
- Extends: [Survey of terminal UIs for coding agents](tui-survey.md). This page does not repeat that survey.

This page shows three directions for the look of `lott`.
Each direction has a principle, a palette, glyphs, rules for borders, spacing and wording, and mock frames.
The user selects one direction. The section [Selected direction](#selected-direction) records the selection.

## Question

Which look gives `lott` its own identity in a truecolor terminal, and stays usable at 16 colours and in ASCII?

The answer must obey these fixed points:

| Fixed point | Source |
| --- | --- |
| One column: transcript, live area, composer, footer. All other views are overlays. | [0008](../decisions/0008-shape-of-the-tui.md) |
| The default keys stay. Help, palette, hints and the first screen can change. | The user, for this task |
| A signature truecolor theme becomes the default on truecolor terminals. | The user, for this task |
| Each text colour has a contrast ratio of 4.5:1 or more on its background. | [themes spec, Contrast](../../openspec/specs/themes/spec.md#requirement-contrast) |
| With `ui.ascii = true`, each character that `lott` adds is from U+0020 to U+007E. | [accessibility spec, ASCII symbols](../../openspec/specs/accessibility/spec.md#requirement-ascii-symbols) |
| Colour is never the only signal. | [accessibility spec](../../openspec/specs/accessibility/spec.md#requirement-colour-is-never-the-only-signal) |
| Each action is reachable at 40 columns and 10 rows. | [accessibility spec](../../openspec/specs/accessibility/spec.md#requirement-use-at-the-smallest-screen) |

The third fixed point changes a part of [0009](../decisions/0009-scope-of-the-first-tui.md): today the default theme takes its colours from the terminal.
The spec task must add a decision record that replaces that row.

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
5. Truecolor colours fall back to fewer colours. Codex CLI uses 256 colours, then the default colour ([`terminal_palette.rs` L38-46](https://github.com/openai/codex/blob/d4b236c37e48c5b1e990c3a794aee6d572b5c748/codex-rs/tui/src/terminal_palette.rs), checked). Lip Gloss, the style library of Crush, downsamples colours to the best available depth ([README, "Automatically Downsampling Colors"](https://github.com/charmbracelet/lipgloss#automatically-downsampling-colors), checked). Helix falls back to `base16_default`. Claude Code, Gemini CLI and Helix follow the light or dark background, as the table shows.

What this means for `lott`:

- Each colour is taken: orange (Claude Code), blue (Codex CLI, OpenCode), violet and pink (Crush, Gemini CLI). Teal and brass are free. Crush uses mint only as a third colour.
- The marks `›`, `└`, `✦`, `⏺` and `⎿` belong to other products. A direction that uses one of them for the same job looks like a copy.
- Amp states the case for one strong default look over many themes.

## Weak points of the present screen

A scratch program outside the repository drew these frames.
It called `lott_tui::view` on a `TestBackend` of 80 by 24, at commit `fa42c12`.
Each file reference on this page is at commit `fa42c12`.
The inline snapshots in `crates/lott-tui/tests/screen.rs` and `crates/lott-tui/tests/transcript.rs` show the same parts at 40 by 10.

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

| | Margin | Ledger | Aurora |
| --- | --- | --- | --- |
| Principle | Marks live in the margin. Text stays plain. | Each row tells what it is. | Planes of colour, not lines. |
| Signature colour | Teal `#3fcab5` | Brass `#e2b552` | Violet `#b9a0ff` to mint `#6fe0c0` |
| Lines | One rule above the composer. No boxes. | Rounded boxes for composer, overlays, dialogs and diffs. | No line characters. |
| Transcript rows at 80 by 24 | 21 | 20 | 20 |
| Left gutter | 2 columns | 8 columns, with a label | 3 columns |
| New colour roles | None | None | `surface_background`, `chip_background`, `accent_alt` |
| Wording | Calm, short, imperative | Terse labels and nouns, lower case | Friendly full sentences, second person |
| 16 colours | Keeps all of its look | Keeps its boxes and labels | Loses its planes |

Each palette has a dark variant and a light variant.
`lott` selects the variant with the background rule of the [themes spec](../../openspec/specs/themes/spec.md#requirement-background), as it does for the theme `terminal`.
The present rule for fixed themes forbids this change, so the spec task must change that rule for the signature theme.

Each direction keeps these parts the same:

- The one-column structure and the regions of [0008](../decisions/0008-shape-of-the-tui.md).
- Each default key. The frames show only default keys.
- The status marks of the tool calls: `○`, `●`, `✓`, `✗`, `⊘`, `◌` and `‖`, with their ASCII forms.
- The `+` and `-` signs in the first column of a diff line.
- One spelling for keys: `Ctrl+P`, `Shift+Tab`, `PageUp`, as `Key::label` writes them today.
- Footer hints for the view that has the keys. This repairs weak points 4 and 5.
- The diff of a permission request shows only in the dialog. This repairs weak point 6.
- Old and new line numbers in the diff gutter. This repairs weak point 11.

All mock frames show the same story: the user asks Claude Code to fix a parser test.
The frames are 80 columns by 24 rows. A frame shows the cells, not the colours. The preview files show the colours.

To see the colours, run this command in a truecolor terminal with 80 columns or more:

```sh
cat docs/research/ui-identity/margin.ansi
```

Each preview file has the six frames in truecolor on the dark reference background `#1e1e1e`.
It then has the transcript in the light variant on `#ffffff`, the 16-colour fallback, and the ASCII fallback.

### Margin

**Principle:** marks live in the margin, and text stays plain.
`lott` owns the two left columns and one rule. The agent owns the rest of the screen.

**Signature:** teal, the `▎` mark of the user turn, and a screen with almost no lines.
Teal continues the `cyan` accent of the present theme `terminal`.

#### Glyphs

| Use | Glyph | ASCII form |
| --- | --- | --- |
| User message | `▎` in `accent`, on the `user_background` band | `\|` |
| Composer prompt | `▎`, the same mark as the user message | `\|` |
| Filter, selected row | `›` | `>` |
| Spinner | `⠁ ⠂ ⠄ ⡀ ⢀ ⠠ ⠐ ⠈`: one dot moves | `\| / - \\`, as today |
| Detail of a tool call | `└` | `` ` `` |
| Rule | `─` | `-` |
| Separator | `·` | `-` |
| Status marks of a tool call | `○ ● ✓ ✗ ⊘ ◌ ‖`, as today | `o * + x - . =`, as today |
| Scroll keys in a hint | `↑↓` | `Up/Down` |

#### Rules

| Rule | Text |
| --- | --- |
| Border | No box. One full-width rule `─` stands above the composer. It is `border_focus` when the composer has the keys, and `border` if not. The rule holds the composer labels on its left: mode, vim state, stash, shell. An overlay or a dialog starts with a rule that holds its title on the left and a count or a key on the right. |
| Spacing | Column 0 holds the marks of `lott`. Text starts at column 2. The detail of a tool call and a diff start at column 4. One empty row separates two items of a turn. The rows of one tool group have no empty row. |
| Wording | Short sentences in the imperative, in sentence case. A hint is a key and a verb with no colon: `Esc interrupt`. Rows and hints have no full stop. `lott` never writes "I". Counts are numerals. |

#### Frames

##### First screen

```text

  ▎ lott 0.1.0
  ▎ Claude Code in ~/work/app

  Ask for a change. These keys help:

    ?          Show each key
    Ctrl+P     Run a command by its name
    @          Attach a file
    !          Run a shell command
    Shift+Tab  Change the mode










────────────────────────────────────────────────────────────────────────────────
▎ Ask Claude Code
? keys · / commands · @ files                        default · opus · 0% context
```

##### Transcript with a tool call and a diff

```text
▎ fix the failing parser test

  The test fails because parse drops the last token. I will read the parser.

  ✓ Read src/parser.rs
  ✓ Edit src/parser.rs  +1 -1
    11 11   fn parse(s: &str) {
    12    -     let n = s.len() - 1;
       12 +     let n = s.len();
    13 13       walk(&s[..n])
  ✓ Run cargo test  4.2s
    └ test result: ok. 128 passed; 0 failed

  The test passes now. The off-by-one was in parse.







────────────────────────────────────────────────────────────────────────────────
▎ Ask Claude Code
? keys · / commands · @ files                       default · opus · 12% context
```

##### Composer with footer, in a busy turn

```text
  ✓ Read src/parser.rs
  ✓ Edit src/parser.rs  +1 -1
    11 11   fn parse(s: &str) {
    12    -     let n = s.len() - 1;
       12 +     let n = s.len();
    13 13       walk(&s[..n])
  ✓ Run cargo test  4.2s
    └ test result: ok. 128 passed; 0 failed

  The test passes now. The off-by-one was in parse.








⠂ Working 8s · Esc interrupt
  1 queued: also update the changelog · Alt+Up edit
─ plan ─────────────────────────────────────────────────────────────────────────
▎ now add a test for the empty input, and one
  for a string with only spaces
Enter queue · Ctrl+X interrupt and send                plan · opus · 12% context
```

##### Permission dialog

```text
▎ fix the failing parser test

  The test fails because parse drops the last token. I will read the parser.

  ✓ Read src/parser.rs
  ○ Edit src/parser.rs  +1 -1  waits for you






─ Permission ───────────────────────────────────────────────────────────────────

  Claude Code asks to run Edit src/parser.rs

    12    -     let n = s.len() - 1;
       12 +     let n = s.len();

› 1  Yes                                                                     y
  2  Yes, and allow edits this session                                       a
  3  No, and tell Claude what to do                                          n

Enter answer · 1-3 or the letter · Ctrl+F full view · Esc interrupt
```

##### Command palette

```text
─ Commands ───────────────────────────────────────────────────────── 9 matches ─

› ses

  Sessions
› New session                                                           Ctrl+N
  Session list                                                              F2
  Next session                                                           Alt+.
  Previous session                                                       Alt+,
  Next session that waits for you                                        Alt+W
  Rename session
  Fork session
  Close session
  Session options




  session.new · Make a new session and show it


────────────────────────────────────────────────────────────────────────────────
▎ Ask Claude Code
Enter run · ↑↓ move · Esc close
```

##### Help

```text
─ Keys ─────────────────────────────────────────────────────────────── F1 or ? ─

  Prompt
› Enter          Send the draft, or queue it
  Ctrl+X         Send now into a busy turn
  Shift+Enter    Put a line break in the draft
  Ctrl+G         Edit the draft in the external editor
  Ctrl+R         Search the prompt history

  Transcript
  PageUp         Scroll up half a page
  Ctrl+O         Show more or less detail
  Alt+T          Show or fold the thoughts
  F3             Open the transcript viewer

  App
  Ctrl+P         Run a command by its name
  Esc            Close the top view, or interrupt the turn
  Ctrl+C         Clear the draft, interrupt, then quit
  ↓ 31 more keys

────────────────────────────────────────────────────────────────────────────────
▎ Ask Claude Code
↑↓ move · Ctrl+P commands · Esc close
```

#### 16-colour fallback

At 16 colours, Margin uses the values of the theme `terminal`, with one change: `accent` is `cyan bold`.
The band of the user message is `bright_black` on a dark terminal and `white` on a light terminal, as today.
The look stays the same, because Margin uses no other plane.

#### ASCII fallback

##### Transcript in ASCII

```text
| fix the failing parser test

  The test fails because parse drops the last token. I will read the parser.

  + Read src/parser.rs
  + Edit src/parser.rs  +1 -1
    11 11   fn parse(s: &str) {
    12    -     let n = s.len() - 1;
       12 +     let n = s.len();
    13 13       walk(&s[..n])
  + Run cargo test  4.2s
    ` test result: ok. 128 passed; 0 failed

  The test passes now. The off-by-one was in parse.







--------------------------------------------------------------------------------
| Ask Claude Code
? keys - / commands - @ files                       default - opus - 12% context
```

##### Permission dialog in ASCII

```text
| fix the failing parser test

  The test fails because parse drops the last token. I will read the parser.

  + Read src/parser.rs
  o Edit src/parser.rs  +1 -1  waits for you






- Permission -------------------------------------------------------------------

  Claude Code asks to run Edit src/parser.rs

    12    -     let n = s.len() - 1;
       12 +     let n = s.len();

> 1  Yes                                                                     y
  2  Yes, and allow edits this session                                       a
  3  No, and tell Claude what to do                                          n

Enter answer - 1-3 or the letter - Ctrl+F full view - Esc interrupt
```

#### Palette

| Swatch | Dark | Light | Roles | Lowest ratio, dark / light |
| --- | --- | --- | --- | --- |
| `fg` | `#e3e5e4` | `#1d2322` | `text`, `agent`, `syntax_operator` | 5.5 / 11.0 |
| `fg_strong` | `#f4f6f5` | `#0c1110` | `user`, `selection_text` | 11.3 / 15.9 |
| `dim` | `#9ba3a1` | `#596260` | `text_dim`, `thought`, `diff_context`, `mode_default`, `syntax_comment`, `syntax_punctuation` | 4.7 / 5.2 |
| `line` | `#8d9593` | `#636c6a` | `border` | 5.4 / 5.4 |
| `teal` | `#3fcab5` | `#00715f` | `accent`, `border_focus` | 6.0 / 5.0 |
| `user_bg` | `#243230` | `#e2f1ee` | `user_background` | 6.6 / 5.1 |
| `green` | `#86cf8f` | `#25713a` | `success` | 9.0 / 6.0 |
| `yellow` | `#e3bb5c` | `#7f5a00` | `warning`, `mode_other` | 9.2 / 6.2 |
| `red` | `#f27f7f` | `#b42b33` | `error` | 6.4 / 6.3 |
| `blue` | `#7db7e8` | `#1d5fa3` | `info`, `link` | 7.8 / 6.5 |
| `sel_bg` | `#173b36` | `#d5f0eb` | `selection_background` | 4.7 / 5.0 |
| `match_bg` | `#5a4810` | `#f6de86` | `match_background` | 7.0 / 11.9 |
| `match_cur_bg` | `#16655a` | `#9fe3d8` | `match_current_background` | 5.5 / 11.0 |
| `add` | `#91d89c` | `#1b652b` | `diff_added` | 5.3 / 5.3 |
| `del` | `#f59c9c` | `#a8282b` | `diff_removed` | 5.4 / 4.7 |
| `add_bg` | `#1d3324` | `#e4f4e7` | `diff_added_background` | 8.1 / 6.2 |
| `del_bg` | `#3a2225` | `#fbe7e7` | `diff_removed_background` | 7.0 / 5.9 |
| `add_word` | `#2a5234` | `#c3e7ca` | `diff_added_word_background` | 5.3 / 5.3 |
| `del_word` | `#5c2d31` | `#f6caca` | `diff_removed_word_background` | 5.4 / 4.7 |
| `shell` | `#c7a2f2` | `#7238ad` | `shell` | 7.8 / 7.3 |
| `code_bg` | `#232928` | `#f2f5f4` | `code_background` | 5.7 / 5.7 |
| `kw` | `#c7a2f2` | `#7238ad` | `syntax_keyword` | 7.0 / 6.6 |
| `str` | `#a9d78b` | `#2d6a1b` | `syntax_string` | 9.0 / 6.0 |
| `num` | `#e3bb5c` | `#7f5100` | `syntax_number`, `syntax_constant` | 8.1 / 6.2 |
| `type` | `#6fd2c3` | `#00695c` | `syntax_type` | 8.2 / 6.0 |
| `fn` | `#7db7e8` | `#1d5fa3` | `syntax_function` | 6.9 / 5.9 |

Preview file: [`ui-identity/margin.ansi`](ui-identity/margin.ansi).

### Ledger

**Principle:** each row tells what it is.
A label gutter names each item of the transcript. A rounded box holds each region that can have the keys.

**Signature:** brass on cool greys, the label gutter, rounded boxes, and a dotted rule that closes each turn.

#### Glyphs

| Use | Glyph | ASCII form |
| --- | --- | --- |
| Item label | `you`, `agent`, `think`, `note`, `queue`, and the ACP tool kind: `read`, `edit`, `delete`, `move`, `search`, `exec`, `fetch`, `mode`, `tool` | The same words |
| Composer prompt, filter | `❯` | `>` |
| Selected row | `▸` | `>` |
| Box corners | `╭ ╮ ╰ ╯` | `+` |
| Box split | `├ ┤` | `+` |
| Box sides, footer separator | `─ │` | `- \|` |
| End of a turn | `┈` | `-` |
| Spinner | `▖ ▘ ▝ ▗` | `\| / - \\`, as today |
| Detail of a tool call | `└` | `` ` `` |
| No key | `—` | `-` |
| Status marks of a tool call | `○ ● ✓ ✗ ⊘ ◌ ‖`, as today | `o * + x - . =`, as today |

#### Rules

| Rule | Text |
| --- | --- |
| Border | A rounded box holds the composer, each overlay, each dialog and each diff in the transcript. The top border holds the title and the labels. The bottom border of an overlay or a dialog holds its key hints. A split row `├ ┤` separates the parts of one box. A dotted rule `┈` closes each turn with its time and its count of tool calls. |
| Spacing | Columns 1 to 6 hold the label. Text starts at column 8. Items have no empty row between them: the label separates them. Times, counts and sizes align on the right, at column 78. |
| Wording | Labels and titles are lower-case nouns. A hint is a key and a verb: `Esc interrupt`. `│` separates hints and footer items. Numbers come first: `1 of 1`, `ctx 12%`. The chrome has no sentences. |

#### Frames

##### First screen

```text
╭─ lott 0.1.0 ─────────────────────────────────────────────────────────────────╮
│ agent      Claude Code 2.1                                                   │
│ directory  ~/work/app                                                        │
│ session    new                                                               │
│ protocol   ACP 1                                                             │
╰──────────────────────────────────────────────────────────────────────────────╯

 keys   ? all keys   Ctrl+P commands   @ a file   ! shell
        Shift+Tab next mode   F2 sessions











╭─ default ─ opus ─────────────────────────────────────────────── Claude Code ─╮
│ ❯ Ask Claude Code                                                            │
╰──────────────────────────────────────────────────────────────────────────────╯
 Enter send │ ? keys │ / commands │ @ files                 ctx 0% │ ~/work/app
```

##### Transcript with a tool call and a diff

```text
 you    fix the failing parser test                                       14:02
 agent  The test fails because parse drops the last token. I will
        read the parser.
 read   ✓ Read src/parser.rs                                               0.1s
 edit   ✓ Edit src/parser.rs                                       +1 -1   0.2s
        ╭─ src/parser.rs ──────────────────────────────────────────────────────╮
        │ 11 11   fn parse(s: &str) {                                          │
        │ 12    -     let n = s.len() - 1;                                     │
        │    12 +     let n = s.len();                                         │
        │ 13 13       walk(&s[..n])                                            │
        ╰──────────────────────────────────────────────────────────────────────╯
 exec   ✓ Run cargo test                                                   4.2s
          └ test result: ok. 128 passed; 0 failed
 agent  The test passes now. The off-by-one was in parse.
┈┈┈┈┈┈┈┈ done · 12s · 3 tool calls ┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈





╭─ default ─ opus ─────────────────────────────────────────────── Claude Code ─╮
│ ❯ Ask Claude Code                                                            │
╰──────────────────────────────────────────────────────────────────────────────╯
 Enter send │ ? keys │ / commands │ @ files                ctx 12% │ ~/work/app
```

##### Composer with footer, in a busy turn

```text
 read   ✓ Read src/parser.rs                                               0.1s
 edit   ✓ Edit src/parser.rs                                       +1 -1   0.2s
        ╭─ src/parser.rs ──────────────────────────────────────────────────────╮
        │ 11 11   fn parse(s: &str) {                                          │
        │ 12    -     let n = s.len() - 1;                                     │
        │    12 +     let n = s.len();                                         │
        │ 13 13       walk(&s[..n])                                            │
        ╰──────────────────────────────────────────────────────────────────────╯
 exec   ✓ Run cargo test                                                   4.2s
          └ test result: ok. 128 passed; 0 failed







        ▖ working 8s │ Esc interrupt
 queue  1 │ also update the changelog │ Alt+Up edit
╭─ plan ─ opus ────────────────────────────────────────────────── Claude Code ─╮
│ ❯ now add a test for the empty input, and one                                │
│   for a string with only spaces                                              │
╰──────────────────────────────────────────────────────────────────────────────╯
 Enter queue │ Ctrl+X interrupt and send                        ctx 12% │ $0.04
```

##### Permission dialog

```text
 you    fix the failing parser test                                       14:02
 agent  The test fails because parse drops the last token. I will
        read the parser.
 read   ✓ Read src/parser.rs                                               0.1s
 edit   ○ Edit src/parser.rs                                      +1 -1   waits







╭─ permission ─ Edit src/parser.rs ─────────────────────────────────── 1 of 1 ─╮
│ agent   Claude Code                                                          │
│ kind    edit                                                                 │
│ file    src/parser.rs   +1 -1                                                │
│ 12    -     let n = s.len() - 1;                                             │
│    12 +     let n = s.len();                                                 │
├──────────────────────────────────────────────────────────────────────────────┤
│ ▸ 1  y  Yes                                                                  │
│   2  a  Yes, and allow edits this session                                    │
│   3  n  No, and tell Claude what to do                                       │
╰─ Enter answer │ Ctrl+F full view │ Esc interrupt ────────────────────────────╯
 keys go to the dialog                                     ctx 12% │ ~/work/app
```

##### Command palette

```text
╭─ commands ────────────────────────────────────────────────────────── 9 of 9 ─╮
│ ❯ ses                                                                        │
├──────────────────────────────────────────────────────────────────────────────┤
│   command                            key        id                           │
│ ▸ New session                        Ctrl+N     session.new                  │
│   Session list                       F2         session.list                 │
│   Next session                       Alt+.      session.next                 │
│   Previous session                   Alt+,      session.previous             │
│   Next session that waits            Alt+W      session.next_waiting         │
│   Rename session                     —          session.rename               │
│   Fork session                       —          session.fork                 │
│   Close session                      —          session.close                │
│   Session options                    —          session.config               │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
╰─ Enter run │ ↑↓ move │ Esc close ────────────────────────────────────────────╯
╭─ default ─ opus ─────────────────────────────────────────────── Claude Code ─╮
│ ❯ Ask Claude Code                                                            │
╰──────────────────────────────────────────────────────────────────────────────╯
 keys go to the palette                                    ctx 12% │ ~/work/app
```

##### Help

```text
╭─ keys ────────────────────────────────────────────────────────────── F1 · ? ─╮
│ prompt                             │ transcript                              │
│ Enter        send or queue         │ PageUp       scroll up                  │
│ Ctrl+X       send now              │ PageDown     scroll down                │
│ Shift+Enter  new line              │ Ctrl+O       more detail                │
│ Ctrl+G       external editor       │ Alt+T        thoughts                   │
│ Ctrl+S       stash the draft       │ F3           viewer                     │
│ Ctrl+R       history search        │ F4           diff review                │
│ Alt+Up       edit last queued      │ Alt+C        copy answer                │
│ app                                │ session                                 │
│ Ctrl+P       commands              │ Ctrl+N       new session                │
│ Esc          close or interrupt    │ F2           session list               │
│ Ctrl+C       clear, stop, quit     │ Alt+. Alt+,  next, before               │
│ Ctrl+Z       suspend               │ Shift+Tab    next mode                  │
│ F12          protocol log          │ Alt+M        model                      │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
╰─ ↑↓ scroll │ Esc close │ 27 more below ──────────────────────────────────────╯
╭─ default ─ opus ─────────────────────────────────────────────── Claude Code ─╮
│ ❯ Ask Claude Code                                                            │
╰──────────────────────────────────────────────────────────────────────────────╯
 keys go to the help                                       ctx 12% │ ~/work/app
```

#### 16-colour fallback

At 16 colours, Ledger uses the values of the theme `terminal`, with these changes:

| Role | Value |
| --- | --- |
| `accent` | `bright_yellow bold` |
| `border_focus` | `bright_yellow` |
| `mode_other` | `yellow bold` |
| `syntax_keyword` | `bright_yellow bold` |
| `user_background` | `default`, because Ledger draws no band |

The boxes and the labels carry the look, so the look stays.

#### ASCII fallback

##### Transcript in ASCII

```text
 you    fix the failing parser test                                       14:02
 agent  The test fails because parse drops the last token. I will
        read the parser.
 read   + Read src/parser.rs                                               0.1s
 edit   + Edit src/parser.rs                                       +1 -1   0.2s
        +- src/parser.rs ------------------------------------------------------+
        | 11 11   fn parse(s: &str) {                                          |
        | 12    -     let n = s.len() - 1;                                     |
        |    12 +     let n = s.len();                                         |
        | 13 13       walk(&s[..n])                                            |
        +----------------------------------------------------------------------+
 exec   + Run cargo test                                                   4.2s
          ` test result: ok. 128 passed; 0 failed
 agent  The test passes now. The off-by-one was in parse.
-------- done - 12s - 3 tool calls ---------------------------------------------





+- default - opus ----------------------------------------------- Claude Code -+
| > Ask Claude Code                                                            |
+------------------------------------------------------------------------------+
 Enter send | ? keys | / commands | @ files                ctx 12% | ~/work/app
```

##### Permission dialog in ASCII

```text
 you    fix the failing parser test                                       14:02
 agent  The test fails because parse drops the last token. I will
        read the parser.
 read   + Read src/parser.rs                                               0.1s
 edit   o Edit src/parser.rs                                      +1 -1   waits







+- permission - Edit src/parser.rs ----------------------------------- 1 of 1 -+
| agent   Claude Code                                                          |
| kind    edit                                                                 |
| file    src/parser.rs   +1 -1                                                |
| 12    -     let n = s.len() - 1;                                             |
|    12 +     let n = s.len();                                                 |
+------------------------------------------------------------------------------+
| > 1  y  Yes                                                                  |
|   2  a  Yes, and allow edits this session                                    |
|   3  n  No, and tell Claude what to do                                       |
+- Enter answer | Ctrl+F full view | Esc interrupt ----------------------------+
 keys go to the dialog                                     ctx 12% | ~/work/app
```

#### Palette

| Swatch | Dark | Light | Roles | Lowest ratio, dark / light |
| --- | --- | --- | --- | --- |
| `fg` | `#dcdfe5` | `#1f232a` | `text`, `agent`, `syntax_operator` | 5.3 / 9.5 |
| `fg_strong` | `#f1f3f6` | `#0e1116` | `user`, `selection_text` | 10.6 / 15.1 |
| `dim` | `#979eab` | `#58606d` | `text_dim`, `thought`, `diff_context`, `mode_default`, `syntax_comment`, `syntax_punctuation` | 5.7 / 5.8 |
| `line` | `#8e95a1` | `#5f6774` | `border` | 5.5 / 5.7 |
| `brass` | `#e2b552` | `#7a5800` | `accent`, `border_focus` | 6.2 / 5.2 |
| `user_bg` | `#272a31` | `#eef0f4` | `user_background` | 12.9 / 16.6 |
| `green` | `#78c9a0` | `#1e6b48` | `success` | 8.5 / 6.5 |
| `yellow` | `#f2a05f` | `#a14a00` | `warning`, `mode_other` | 7.9 / 6.0 |
| `red` | `#f07571` | `#b3262b` | `error` | 5.9 / 6.5 |
| `blue` | `#86aee6` | `#2457a0` | `info`, `link` | 7.3 / 7.1 |
| `sel_bg` | `#3e3725` | `#f3e5bf` | `selection_background` | 6.2 / 5.2 |
| `match_bg` | `#4f4419` | `#f7dd8a` | `match_background` | 7.2 / 11.8 |
| `match_cur_bg` | `#6c5518` | `#efc35c` | `match_current_background` | 5.3 / 9.5 |
| `add` | `#83d3a5` | `#1b6440` | `diff_added` | 5.1 / 5.3 |
| `del` | `#f38f8c` | `#a52727` | `diff_removed` | 4.8 / 4.9 |
| `add_bg` | `#1c3128` | `#e5f3ec` | `diff_added_background` | 7.8 / 6.2 |
| `del_bg` | `#3a2326` | `#fbe8e7` | `diff_removed_background` | 6.3 / 6.1 |
| `add_word` | `#28503d` | `#c2e6d2` | `diff_added_word_background` | 5.1 / 5.3 |
| `del_word` | `#5d2e30` | `#f6cbc9` | `diff_removed_word_background` | 4.8 / 4.9 |
| `shell` | `#bba1f2` | `#6c3cb0` | `shell` | 7.5 / 7.2 |
| `code_bg` | `#23252a` | `#f4f5f7` | `code_background` | 5.7 / 5.5 |
| `kw` | `#e2b552` | `#7a5800` | `syntax_keyword` | 8.0 / 6.0 |
| `str` | `#9dd28c` | `#2f6a1d` | `syntax_string` | 8.8 / 6.0 |
| `num` | `#f2a05f` | `#a14a00` | `syntax_number`, `syntax_constant` | 7.3 / 5.5 |
| `type` | `#80c6db` | `#11677d` | `syntax_type` | 8.0 / 5.9 |
| `fn` | `#86aee6` | `#2457a0` | `syntax_function` | 6.7 / 6.5 |

Preview file: [`ui-identity/ledger.ansi`](ui-identity/ledger.ansi).

### Aurora

**Principle:** planes of colour, not lines.
Each region is a tinted plane. Each key is a chip. The screen has no line character.

**Signature:** a gradient wordmark from violet to mint, the `◆` mark, and soft planes.

#### Glyphs

| Use | Glyph | ASCII form |
| --- | --- | --- |
| Wordmark | `lott` in half blocks `█ ▀ ▄`, with a gradient from `accent` to `accent_alt` | `#` blocks. At 16 colours, the wordmark is `accent`. |
| User message, composer prompt, filter, selected option | `◆` | `*` |
| Spinner | `◜ ◝ ◞ ◟` | `\| / - \\`, as today |
| Key chip | ` Ctrl+P ` on `chip_background` | `[Ctrl+P]` when the colour depth is `none` |
| Title chip | ` Commands ` in `accent`, reversed | `[Commands]` when the colour depth is `none` |
| Separator | `·` | `-` |
| Status marks of a tool call | `○ ● ✓ ✗ ⊘ ◌ ‖`, as today | `o * + x - . =`, as today |

#### Rules

| Rule | Text |
| --- | --- |
| Border | No line character. The composer, each overlay and each dialog are planes of `surface_background`. The user message is a plane of `user_background`. A diff line is a plane of its diff background. A plane has one empty row above and below its text where the room permits. |
| Spacing | Text of the transcript starts at column 3. A plane spans the full width. One empty row separates two items. An overlay leaves one empty row above the composer plane. |
| Wording | Friendly sentences in the second person, with a verb: `Press Esc to stop it`, `1 message waits in the queue`. A hint names the result: `Enter queues it`. |

Aurora needs three new roles in the themes spec:

| Role | Meaning |
| --- | --- |
| `surface_background` | The plane of the composer, of an overlay and of a dialog |
| `chip_background` | The background of a key chip and of a text field |
| `accent_alt` | The second colour of the wordmark gradient |

#### Frames

##### First screen

```text

   █     ▄▀▀▄  ▀█▀  ▀█▀
   █     █  █   █    █
   ▀▀▀▀   ▀▀    ▀    ▀  0.1.0

   Hi. Claude Code is ready in ~/work/app.
   What do you want to change? These keys help you start:

    ?  every key    Ctrl+P  every command    @  a file    !  shell












  ◆ Ask Claude Code anything

   default  opus · 0% of the context used        ? keys   / commands   @ files
```

##### Transcript with a tool call and a diff

```text
 ◆ fix the failing parser test

   The test fails because parse drops the last token. I will read the
   parser.

   ✓ Read src/parser.rs
   ✓ Edit src/parser.rs  +1 -1
     11 11   fn parse(s: &str) {
     12    -     let n = s.len() - 1;
        12 +     let n = s.len();
     13 13       walk(&s[..n])
   ✓ Run cargo test · 4.2s
     test result: ok. 128 passed; 0 failed

   The test passes now. The off-by-one was in parse.






  ◆ Ask Claude Code anything

   default  opus · 12% of the context used       ? keys   / commands   @ files
```

##### Composer with footer, in a busy turn

```text
   ✓ Read src/parser.rs
   ✓ Edit src/parser.rs  +1 -1
     11 11   fn parse(s: &str) {
     12    -     let n = s.len() - 1;
        12 +     let n = s.len();
     13 13       walk(&s[..n])
   ✓ Run cargo test · 4.2s
     test result: ok. 128 passed; 0 failed

   The test passes now. The off-by-one was in parse.







  ◜ Working for 8s · press Esc to stop it
  1 message waits in the queue: also update the changelog · Alt+Up

  ◆ now add a test for the empty input, and one
    for a string with only spaces

   plan  opus · 12% of the context used     Enter queues it   Ctrl+X sends now
```

##### Permission dialog

```text
 ◆ fix the failing parser test

   The test fails because parse drops the last token. I will read the
   parser.

   ✓ Read src/parser.rs
   ○ Edit src/parser.rs  +1 -1  · waits for your answer




   Permission   Claude Code needs your answer

  Claude Code wants to run Edit src/parser.rs
     12    -     let n = s.len() - 1;
        12 +     let n = s.len();

  ◆ Yes                                                                 1 · y
    Yes, and allow edits this session                                   2 · a
    No, and tell Claude what to do                                      3 · n

  Press a key, or Enter for the row with ◆. Ctrl+F shows all of it.

   default  opus · 12% of the context used                  Esc stops the turn
```

##### Command palette

```text

   Commands   9 commands match "ses"

   ◆ ses

  New session                       session.new              Ctrl+N
  Session list                      session.list             F2
  Next session                      session.next             Alt+.
  Previous session                  session.previous         Alt+,
  Next session that waits for you   session.next_waiting     Alt+W
  Rename session                    session.rename
  Fork session                      session.fork
  Close session                     session.close
  Session options                   session.config

  Enter runs it · ↑↓ moves · Esc closes





  ◆ Ask Claude Code anything

   default  opus · 12% of the context used                 Esc closes the view
```

##### Help

```text

   Keys   F1 or ? opens this view at any time

  Write a prompt
   Enter         Send the draft, or queue it in a busy turn
   Ctrl+X        Send now, and interrupt the turn
   Shift+Enter   Start a new line
   Ctrl+G        Write the draft in your editor

  Read the transcript
   PageUp        Scroll up by half a page
   Ctrl+O        Show more or less detail
   F3            Open the transcript viewer

  Move around
   Ctrl+P        Find any command by its name
   Esc           Close this view, or stop the turn
  31 more keys below · ↑↓ scrolls · Esc closes



  ◆ Ask Claude Code anything

   default  opus · 12% of the context used                 Esc closes the view
```

#### 16-colour fallback

At 16 colours, Aurora uses the values of the theme `terminal`, with these changes:

| Role | Value |
| --- | --- |
| `accent` | `magenta bold` |
| `accent_alt` | `bright_cyan bold` |
| `border_focus` | `magenta` |
| `selection_background` | `magenta` |
| `selection_text` | `black` |
| `surface_background` | `default` |
| `chip_background` | `default reverse` |

The planes vanish, because the 16 ANSI colours have no safe tint for a plane.
Most of the identity is then gone. Only the marks, the chips and the wording stay.

#### ASCII fallback

##### Transcript in ASCII

```text
 * fix the failing parser test

   The test fails because parse drops the last token. I will read the
   parser.

   + Read src/parser.rs
   + Edit src/parser.rs  +1 -1
     11 11   fn parse(s: &str) {
     12    -     let n = s.len() - 1;
        12 +     let n = s.len();
     13 13       walk(&s[..n])
   + Run cargo test - 4.2s
     test result: ok. 128 passed; 0 failed

   The test passes now. The off-by-one was in parse.






  * Ask Claude Code anything

   default  opus - 12% of the context used       ? keys   / commands   @ files
```

##### Permission dialog in ASCII

```text
 * fix the failing parser test

   The test fails because parse drops the last token. I will read the
   parser.

   + Read src/parser.rs
   o Edit src/parser.rs  +1 -1  - waits for your answer




   Permission   Claude Code needs your answer

  Claude Code wants to run Edit src/parser.rs
     12    -     let n = s.len() - 1;
        12 +     let n = s.len();

  * Yes                                                                 1 - y
    Yes, and allow edits this session                                   2 - a
    No, and tell Claude what to do                                      3 - n

  Press a key, or Enter for the row with *. Ctrl+F shows all of it.

   default  opus - 12% of the context used                  Esc stops the turn
```

#### Palette

| Swatch | Dark | Light | Roles | Lowest ratio, dark / light |
| --- | --- | --- | --- | --- |
| `fg` | `#ecebf4` | `#1e1b2b` | `text`, `agent`, `syntax_operator` | 6.6 / 11.1 |
| `fg_strong` | `#ffffff` | `#0d0a18` | `user`, `selection_text` | 11.8 / 13.7 |
| `dim` | `#a4a1b8` | `#5c5872` | `text_dim`, `thought`, `diff_context`, `mode_default`, `syntax_comment`, `syntax_punctuation` | 4.6 / 4.8 |
| `line` | `#a4a1b8` | `#5c5872` | `border` | 6.6 / 6.8 |
| `violet` | `#b9a0ff` | `#6234d9` | `accent`, `border_focus` | 5.3 / 4.9 |
| `mint` | `#6fe0c0` | `#00715f` | `accent_alt` | 10.4 / 6.0 |
| `user_bg` | `#2e2944` | `#efebff` | `user_background` | 6.3 / 6.0 |
| `surface` | `#29273a` | `#f4f2fb` | `surface_background` | 5.8 / 6.1 |
| `chip` | `#3a3654` | `#e3def7` | `chip_background` | 4.6 / 5.0 |
| `green` | `#7fd99a` | `#1d6b3a` | `success` | 9.8 / 6.5 |
| `yellow` | `#f0c36a` | `#7f5500` | `warning`, `mode_other` | 6.9 / 5.0 |
| `red` | `#ff8080` | `#b3262b` | `error` | 6.9 / 6.5 |
| `blue` | `#8fb4ff` | `#2a55b8` | `info`, `link` | 8.1 / 6.8 |
| `sel_bg` | `#3a3064` | `#ddd2ff` | `selection_background` | 4.7 / 4.8 |
| `match_bg` | `#5b4a16` | `#f7df8c` | `match_background` | 7.3 / 12.7 |
| `match_cur_bg` | `#7a3d63` | `#f7c4dc` | `match_current_background` | 6.6 / 11.1 |
| `add` | `#8be0a4` | `#1b6436` | `diff_added` | 5.3 / 5.4 |
| `del` | `#ff9a9a` | `#a8262b` | `diff_removed` | 5.0 / 4.8 |
| `add_bg` | `#1f3527` | `#e6f4ea` | `diff_added_background` | 8.3 / 6.3 |
| `del_bg` | `#3d2329` | `#fbe8ea` | `diff_removed_background` | 7.0 / 6.0 |
| `add_word` | `#2c573a` | `#c4e7cf` | `diff_added_word_background` | 5.3 / 5.4 |
| `del_word` | `#66303a` | `#f6c9cf` | `diff_removed_word_background` | 5.0 / 4.8 |
| `shell` | `#ffb27a` | `#9a4400` | `shell` | 9.4 / 6.6 |
| `code_bg` | `#24222f` | `#f6f5fa` | `code_background` | 6.2 / 6.0 |
| `kw` | `#c9a8ff` | `#6234d9` | `syntax_keyword` | 7.8 / 6.4 |
| `str` | `#a6dd8c` | `#2d6a1b` | `syntax_string` | 9.9 / 6.1 |
| `num` | `#f0c36a` | `#7f5100` | `syntax_number`, `syntax_constant` | 9.5 / 6.3 |
| `type` | `#7fd6e0` | `#0e6874` | `syntax_type` | 9.4 / 6.0 |
| `fn` | `#8fb4ff` | `#2a55b8` | `syntax_function` | 7.5 / 6.3 |

Preview file: [`ui-identity/aurora.ansi`](ui-identity/aurora.ansi).

## Comparison

| Topic | Margin | Ledger | Aurora |
| --- | --- | --- | --- |
| Identity in a screenshot | Medium: teal, the `▎` rule and the user band | High: the label gutter and rounded boxes | Highest: wordmark, gradient and planes |
| Rows for the transcript | 21 of 24 | 20 of 24 | 20 of 24 |
| Columns for text at 40 columns | 38 | 32 | 37 |
| Spec work | Glyphs, wording, footer hints, first screen | The same, and a label for each item kind, table layouts for help and palette | The same, and 3 new roles, a wordmark and plane rules |
| 16-colour fallback | Same look | Same look | Planes vanish, chips become reverse text |
| ASCII fallback | One rule of `-` | Boxes of `+`, `-` and `\|` | Same layout, `*` marks |
| Copy with the terminal selection | Clean | Box sides of the diff come with the text | Clean |
| Risk | Its `└` detail mark and its user band are also in Codex CLI | Boxes in the transcript cost rows on long diffs | Violet is near the Charple of Crush and the gradient of Gemini CLI |

## Recommendation

Select **Margin**.

Reasons:

1. It repairs each weak point of the present screen with the least spec work. It needs no new colour role. Aurora needs three.
2. It keeps its look at 16 colours and in ASCII. Aurora loses its planes at 16 colours.
3. It gives the transcript the most room: 21 rows of 24, and 38 columns of 40 at the smallest screen. Ledger gives 32 columns of 40 to text.
4. It follows the pattern of the survey: one hue on neutral greys, and no box around the transcript.
5. Teal continues the `cyan` accent of the present theme `terminal`. No other surveyed product owns teal.
6. Its terminal selection copies clean text. A Ledger diff box adds its sides to the copy.

The strongest case against Margin:

- Margin is the least distinct of the three. Its tinted user band and its `└` mark are also in Codex CLI.
- Amp removed themes to stay "recognizably Amp". By that measure, Ledger is stronger: its labels and boxes stay recognizable at 16 colours and in ASCII.
- Ledger is the better choice if the user values recognition more than room.

Confidence: medium. The evidence covers the code, the specs and six products. It does not include a test with users or real terminals.

What would change the recommendation:

- The user wants a stronger brand on the first screen. Then take the Aurora wordmark into Margin, on the first screen only. The wordmark needs one new role for its second colour.
- A view of the preview files in a real terminal shows that the `▎` mark or the teal looks weak. Then Ledger is next.

## Method

- The contrast ratio is the ratio of WCAG 2.2, as the [themes spec](../../openspec/specs/themes/spec.md#requirement-contrast) asks.
- The reference backgrounds are `#1e1e1e` for dark and `#ffffff` for light, as for the fixed themes.
- The check covers each pair of the contrast pair table of the themes spec, and each pair of text colour and background colour that a frame draws.
- Each palette passes in its dark and its light variant. The palette tables give the lowest ratio of each swatch.
- A script outside the repository made the frames, the preview files and the contrast check. The page and the preview files are its output.

What this page did not check:

- How the palettes look with each colour-vision deficiency. The colour-blind themes stay as they are.
- The 256-colour depth. At that depth, `lott` uses the nearest palette colour, as the themes spec states.
- The frames at 40 by 10. Each direction keeps the rule that an overlay takes the full screen at that size.
- Real terminals. The preview files are only cells. Font, line height and the terminal palette change the look.

## Selected direction

- Direction: **Margin**. See [Margin](#margin).
- Date: 2026-12-07
- Changes that the user asked for: none.

The spec task takes the Margin section as it is: principle, glyphs, rules, frames, 16-colour fallback, ASCII fallback and palette.
The spec task must also do these items from this page:

- Add a decision record that replaces the colour row of [0009](../decisions/0009-scope-of-the-first-tui.md). The signature theme becomes the default on truecolor terminals.
- Change the fixed-theme rule of the themes spec, so that `lott` selects the dark or the light variant from the background.
- Keep the changes that each direction shares. See [The three directions](#the-three-directions).
