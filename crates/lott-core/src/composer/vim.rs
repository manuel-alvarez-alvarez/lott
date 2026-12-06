//! The vim mode of the composer: modes, counts, motions, operators, text
//! objects, the register and the repeat of the last change.
//!
//! The `vim-mode` capability owns the rules. Its keys are fixed: the key map
//! does not change them.

use unicode_segmentation::UnicodeSegmentation;

use super::line_end_pos as line_end;
use super::line_start_pos as line_start;
use super::{Draft, Fragment, KillRing, is_chip_char, next_grapheme, prev_grapheme};
use crate::key::{Key, KeyCode, Modifiers};

/// The largest count. It bounds the work of one command.
pub const MAX_COUNT: u32 = 9999;

/// One indent: the indent of a nested Markdown list.
const INDENT: &str = "  ";

/// The mode of the vim mode, as the label of the composer gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimMode {
    Insert,
    Normal,
    OperatorPending,
    Visual,
    VisualLine,
}

impl VimMode {
    /// The label of the mode on the top border of the composer.
    pub fn label(self) -> &'static str {
        match self {
            VimMode::Insert => "INSERT",
            VimMode::Normal | VimMode::OperatorPending => "NORMAL",
            VimMode::Visual => "VISUAL",
            VimMode::VisualLine => "V-LINE",
        }
    }

    /// The shape of the terminal cursor in the mode.
    pub fn cursor_shape(self) -> CursorShape {
        match self {
            VimMode::Insert => CursorShape::Bar,
            _ => CursorShape::Block,
        }
    }
}

/// The shape of the terminal cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Bar,
    Block,
}

/// What the state does after the vim mode read a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VimReply {
    /// The vim mode used the key.
    Done,
    /// The key is `Esc` with nothing pending: run `app.interrupt`.
    Interrupt,
    /// The key is no vim key. It goes to the next step of the key order.
    Pass,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Insert,
    Normal,
    Visual {
        anchor: usize,
        line: bool,
    },
}

/// A key as the vim mode reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VKey {
    Char(char),
    /// `Home`: the motion `0`, also after a digit.
    Home,
    /// `Ctrl+R`.
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FindKind {
    /// `f`
    To,
    /// `t`
    Till,
    /// `F`
    BackTo,
    /// `T`
    BackTill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Find {
    kind: FindKind,
    c: char,
}

impl Find {
    fn reversed(self) -> Find {
        let kind = match self.kind {
            FindKind::To => FindKind::BackTo,
            FindKind::Till => FindKind::BackTill,
            FindKind::BackTo => FindKind::To,
            FindKind::BackTill => FindKind::Till,
        };
        Find { kind, c: self.c }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Left,
    Right,
    Down,
    Up,
    WordStart { big: bool },
    WordBack { big: bool },
    WordEnd { big: bool },
    LineStart,
    FirstNonBlank,
    LineEnd,
    First,
    Last,
    Find(Find),
    RepeatFind { reverse: bool },
    Bracket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObjectKind {
    Word { big: bool },
    Quote(u8),
    Bracket(u8, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Object {
    inner: bool,
    kind: ObjectKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Delete,
    Change,
    Yank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Motion(Motion),
    Object(Object),
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InsertAt {
    Before,
    After,
    LineStart,
    LineEnd,
    Below,
    Above,
}

/// A command of a visual mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VisualCmd {
    Delete,
    Change,
    Yank,
    Indent,
    Outdent,
    Case,
    Join,
    Put,
    OtherEnd,
    Char,
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cmd {
    Move(Motion, Option<u32>),
    Operate {
        op: Op,
        count: Option<u32>,
        target: Target,
    },
    Insert(InsertAt),
    Subst(u32),
    DeleteChars {
        back: bool,
        count: u32,
    },
    Replace(char, u32),
    Case(u32),
    Join(u32),
    Put {
        before: bool,
        count: u32,
    },
    Undo(u32),
    Redo(u32),
    Repeat(Option<u32>),
    Shift {
        right: bool,
        count: u32,
    },
    StartVisual {
        line: bool,
    },
    Visual(VisualCmd),
    SelectObject(Object),
}

impl Cmd {
    /// The command with the count of a repeat in place of its own count.
    fn with_count(self, count: u32) -> Cmd {
        match self {
            Cmd::Operate { op, target, .. } => Cmd::Operate {
                op,
                count: Some(count),
                target,
            },
            Cmd::Subst(_) => Cmd::Subst(count),
            Cmd::DeleteChars { back, .. } => Cmd::DeleteChars { back, count },
            Cmd::Replace(c, _) => Cmd::Replace(c, count),
            Cmd::Case(_) => Cmd::Case(count),
            Cmd::Join(_) => Cmd::Join(count),
            Cmd::Put { before, .. } => Cmd::Put { before, count },
            Cmd::Shift { right, .. } => Cmd::Shift { right, count },
            other => other,
        }
    }

    /// Whether `.` can repeat the command. A motion, a yank, an undo and a
    /// redo are no change.
    fn is_change(self) -> bool {
        match self {
            Cmd::Operate { op, .. } => op != Op::Yank,
            Cmd::Insert(_)
            | Cmd::Subst(_)
            | Cmd::DeleteChars { .. }
            | Cmd::Replace(..)
            | Cmd::Case(_)
            | Cmd::Join(_)
            | Cmd::Put { .. }
            | Cmd::Shift { .. } => true,
            Cmd::Visual(cmd) => !matches!(
                cmd,
                VisualCmd::Yank | VisualCmd::OtherEnd | VisualCmd::Char | VisualCmd::Line
            ),
            _ => false,
        }
    }
}

/// The size of the selection of a visual change, for its repeat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extent {
    Chars(usize),
    Lines(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Repeat {
    Cmd(Cmd),
    Visual(VisualCmd, Extent),
}

/// The last change, for `.`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    what: Repeat,
    /// The text typed in the stay in insert mode of the change.
    inserted: Option<Fragment>,
}

/// A stay in insert mode that a change started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stay {
    what: Repeat,
    start: usize,
    len: usize,
}

/// The state of the vim mode of one draft.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Vim {
    mode: Mode,
    /// The keys of the command that is not complete.
    keys: Vec<VKey>,
    find: Option<Find>,
    last: Option<Change>,
    /// The column where a run of `j` and `k` started.
    col: Option<usize>,
    stay: Option<Stay>,
}

/// The result of a parse of the pending keys.
enum Parse {
    More,
    Bad,
    Cmd(Cmd),
}

struct Reader<'a> {
    keys: &'a [VKey],
    at: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<VKey, Parse> {
        let key = self.keys.get(self.at).copied().ok_or(Parse::More)?;
        self.at += 1;
        Ok(key)
    }

    fn next_char(&mut self) -> Result<char, Parse> {
        match self.next()? {
            VKey::Char(c) => Ok(c),
            _ => Err(Parse::Bad),
        }
    }

    /// Read the digits of a count. `0` is a digit only after another digit.
    /// Digits after the largest count do nothing.
    fn count(&mut self) -> Option<u32> {
        let mut count: Option<u32> = None;
        while let Some(VKey::Char(c)) = self.keys.get(self.at) {
            let Some(digit) = c.to_digit(10) else { break };
            if digit == 0 && count.is_none() {
                break;
            }
            let value = count.unwrap_or(0) * 10 + digit;
            count = Some(if value > MAX_COUNT {
                count.unwrap_or(0)
            } else {
                value
            });
            self.at += 1;
        }
        count
    }
}

fn multiply(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(1).saturating_mul(b.unwrap_or(1)).min(MAX_COUNT)),
    }
}

fn parse(keys: &[VKey], visual: bool) -> Parse {
    let mut reader = Reader { keys, at: 0 };
    match parse_cmd(&mut reader, visual) {
        Ok(cmd) => Parse::Cmd(cmd),
        Err(parse) => parse,
    }
}

fn parse_cmd(r: &mut Reader, visual: bool) -> Result<Cmd, Parse> {
    let count = r.count();
    let n = count.unwrap_or(1);
    let c = match r.next()? {
        VKey::Redo if !visual => return Ok(Cmd::Redo(n)),
        VKey::Redo => return Err(Parse::Bad),
        VKey::Home => return Ok(Cmd::Move(Motion::LineStart, count)),
        VKey::Char(c) => c,
    };
    if let Some(motion) = parse_motion(c, r)? {
        return Ok(Cmd::Move(motion, count));
    }
    if visual {
        let cmd = match c {
            'd' | 'x' => VisualCmd::Delete,
            'c' => VisualCmd::Change,
            'y' => VisualCmd::Yank,
            '>' => VisualCmd::Indent,
            '<' => VisualCmd::Outdent,
            '~' => VisualCmd::Case,
            'J' => VisualCmd::Join,
            'p' => VisualCmd::Put,
            'o' => VisualCmd::OtherEnd,
            'v' => VisualCmd::Char,
            'V' => VisualCmd::Line,
            'i' | 'a' => return Ok(Cmd::SelectObject(parse_object(c == 'i', r)?)),
            _ => return Err(Parse::Bad),
        };
        return Ok(Cmd::Visual(cmd));
    }
    let operate = |op, target| Cmd::Operate { op, count, target };
    Ok(match c {
        'i' => Cmd::Insert(InsertAt::Before),
        'a' => Cmd::Insert(InsertAt::After),
        'I' => Cmd::Insert(InsertAt::LineStart),
        'A' => Cmd::Insert(InsertAt::LineEnd),
        'o' => Cmd::Insert(InsertAt::Below),
        'O' => Cmd::Insert(InsertAt::Above),
        's' => Cmd::Subst(n),
        'S' => operate(Op::Change, Target::Line),
        'x' => Cmd::DeleteChars {
            back: false,
            count: n,
        },
        'X' => Cmd::DeleteChars {
            back: true,
            count: n,
        },
        'r' => Cmd::Replace(r.next_char()?, n),
        '~' => Cmd::Case(n),
        'J' => Cmd::Join(n),
        'p' => Cmd::Put {
            before: false,
            count: n,
        },
        'P' => Cmd::Put {
            before: true,
            count: n,
        },
        'u' => Cmd::Undo(n),
        '.' => Cmd::Repeat(count),
        '>' | '<' => {
            if r.next_char()? != c {
                return Err(Parse::Bad);
            }
            Cmd::Shift {
                right: c == '>',
                count: n,
            }
        }
        'D' => operate(Op::Delete, Target::Motion(Motion::LineEnd)),
        'C' => operate(Op::Change, Target::Motion(Motion::LineEnd)),
        'Y' => operate(Op::Yank, Target::Line),
        'v' => Cmd::StartVisual { line: false },
        'V' => Cmd::StartVisual { line: true },
        'd' | 'c' | 'y' => {
            let op = match c {
                'd' => Op::Delete,
                'c' => Op::Change,
                _ => Op::Yank,
            };
            let inner = r.count();
            let target = match r.next()? {
                VKey::Char(next) if next == c => Target::Line,
                VKey::Char(next @ ('i' | 'a')) => Target::Object(parse_object(next == 'i', r)?),
                VKey::Char(next) => Target::Motion(parse_motion(next, r)?.ok_or(Parse::Bad)?),
                VKey::Home => Target::Motion(Motion::LineStart),
                VKey::Redo => return Err(Parse::Bad),
            };
            Cmd::Operate {
                op,
                count: multiply(count, inner),
                target,
            }
        }
        _ => return Err(Parse::Bad),
    })
}

fn parse_motion(c: char, r: &mut Reader) -> Result<Option<Motion>, Parse> {
    let find = |kind, r: &mut Reader| -> Result<Option<Motion>, Parse> {
        Ok(Some(Motion::Find(Find {
            kind,
            c: r.next_char()?,
        })))
    };
    Ok(Some(match c {
        'h' => Motion::Left,
        'l' => Motion::Right,
        'j' => Motion::Down,
        'k' => Motion::Up,
        'w' => Motion::WordStart { big: false },
        'W' => Motion::WordStart { big: true },
        'b' => Motion::WordBack { big: false },
        'B' => Motion::WordBack { big: true },
        'e' => Motion::WordEnd { big: false },
        'E' => Motion::WordEnd { big: true },
        '0' => Motion::LineStart,
        '^' => Motion::FirstNonBlank,
        '$' => Motion::LineEnd,
        'G' => Motion::Last,
        'g' => match r.next_char()? {
            'g' => Motion::First,
            _ => return Err(Parse::Bad),
        },
        'f' => return find(FindKind::To, r),
        't' => return find(FindKind::Till, r),
        'F' => return find(FindKind::BackTo, r),
        'T' => return find(FindKind::BackTill, r),
        ';' => Motion::RepeatFind { reverse: false },
        ',' => Motion::RepeatFind { reverse: true },
        '%' => Motion::Bracket,
        _ => return Ok(None),
    }))
}

fn parse_object(inner: bool, r: &mut Reader) -> Result<Object, Parse> {
    let kind = match r.next_char()? {
        'w' => ObjectKind::Word { big: false },
        'W' => ObjectKind::Word { big: true },
        '"' => ObjectKind::Quote(b'"'),
        '\'' => ObjectKind::Quote(b'\''),
        '`' => ObjectKind::Quote(b'`'),
        '(' | ')' | 'b' => ObjectKind::Bracket(b'(', b')'),
        '[' | ']' => ObjectKind::Bracket(b'[', b']'),
        '{' | '}' | 'B' => ObjectKind::Bracket(b'{', b'}'),
        '<' | '>' => ObjectKind::Bracket(b'<', b'>'),
        _ => return Err(Parse::Bad),
    };
    Ok(Object { inner, kind })
}

/// Whether the pending keys are a count and an operator: the
/// operator-pending mode.
fn operator_pending(keys: &[VKey]) -> bool {
    let mut reader = Reader { keys, at: 0 };
    reader.count();
    matches!(keys.get(reader.at), Some(VKey::Char('d' | 'c' | 'y')))
}

/// Whether the next key is the character of `f`, `F`, `t`, `T` or `r`.
fn awaits_char(keys: &[VKey]) -> bool {
    let Some(VKey::Char(last)) = keys.last() else {
        return false;
    };
    if !matches!(last, 'f' | 'F' | 't' | 'T' | 'r') {
        return false;
    }
    // A complete `f<char>` or `r<char>` can end with one of these letters.
    let before = &keys[..keys.len() - 1];
    !awaits_char(before)
}

/// The key of the alias key table, or the character of the key.
fn vim_key_of(key: Key, awaiting: bool, visual: bool) -> Option<VKey> {
    if awaiting {
        return key.text().map(VKey::Char);
    }
    if key == Key::ctrl('r') && !visual {
        return Some(VKey::Redo);
    }
    if key.modifiers == Modifiers::NONE {
        let alias = match key.code {
            KeyCode::Left | KeyCode::Backspace => Some('h'),
            KeyCode::Right | KeyCode::Space => Some('l'),
            KeyCode::Up => Some('k'),
            KeyCode::Down => Some('j'),
            KeyCode::End => Some('$'),
            KeyCode::Delete => Some('x'),
            KeyCode::Home => return Some(VKey::Home),
            _ => None,
        };
        if alias.is_some() {
            return alias.map(VKey::Char);
        }
    }
    key.text().map(VKey::Char)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Exclusive,
    Inclusive,
    Linewise,
}

/// The target of a motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hit {
    pos: usize,
    kind: Kind,
}

/// A range of the draft. A linewise range goes from the start of its first
/// line to the end of its last line, without the line break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    start: usize,
    end: usize,
    lines: bool,
}

impl Draft {
    /// The mode of the vim mode.
    pub fn vim_mode(&self) -> VimMode {
        match self.vim.mode {
            Mode::Insert => VimMode::Insert,
            Mode::Normal if operator_pending(&self.vim.keys) => VimMode::OperatorPending,
            Mode::Normal => VimMode::Normal,
            Mode::Visual { line: false, .. } => VimMode::Visual,
            Mode::Visual { line: true, .. } => VimMode::VisualLine,
        }
    }

    /// The byte range of the selection of a visual mode.
    pub fn vim_selection(&self) -> Option<(usize, usize)> {
        let span = self.selection()?;
        Some((span.start, span.end))
    }

    /// Start insert mode and drop each pending key: the mode at the start of
    /// a session, after a submit and after a clear of the draft.
    pub(crate) fn vim_reset(&mut self) {
        self.vim.mode = Mode::Insert;
        self.vim.keys.clear();
        self.vim.stay = None;
        self.vim.col = None;
    }

    /// Open the edit group of the stay in insert mode.
    pub(crate) fn vim_open_stay(&mut self) {
        if self.hold.is_none() {
            self.hold = Some(false);
        }
    }

    /// `Esc` in insert mode.
    pub(crate) fn vim_escape(&mut self) {
        // A stay that changed nothing is no change for `.`.
        if let Some(stay) = self.vim.stay.take()
            && self.hold == Some(true)
        {
            let inserted = self.inserted_since(stay);
            self.vim.last = Some(Change {
                what: stay.what,
                inserted,
            });
        }
        self.leave_insert();
    }

    fn leave_insert(&mut self) {
        self.vim.mode = Mode::Normal;
        self.vim.keys.clear();
        self.hold = None;
        self.run = None;
        if self.cursor > line_start(&self.text, self.cursor) {
            self.cursor = prev_grapheme(&self.text, self.cursor);
        }
    }

    /// The text typed since the start of `stay`.
    fn inserted_since(&self, stay: Stay) -> Option<Fragment> {
        let added = self.text.len().checked_sub(stay.len)?;
        let end = stay.start.checked_add(added)?;
        (added > 0 && self.text.is_char_boundary(stay.start) && self.text.is_char_boundary(end))
            .then(|| self.fragment(stay.start, end.min(self.text.len())))
    }

    /// Keep the cursor on a character outside insert mode.
    pub(crate) fn vim_settle(&mut self) {
        if self.vim.mode == Mode::Insert {
            return;
        }
        self.cursor = clamp(&self.text, snap(&self.text, self.cursor));
        if let Mode::Visual { anchor, line } = self.vim.mode {
            self.vim.mode = Mode::Visual {
                anchor: clamp(&self.text, snap(&self.text, anchor)),
                line,
            };
        }
    }

    /// A bracketed paste outside insert mode.
    pub(crate) fn vim_paste(&mut self, text: &str, max_lines: u32, max_chars: u32) {
        self.vim.keys.clear();
        self.hold = Some(false);
        if let Some(span) = self.selection() {
            self.cut(span.start, span.end);
            self.cursor = span.start;
            self.vim.mode = Mode::Normal;
        }
        self.paste(text, max_lines, max_chars);
        self.hold = None;
        self.vim_settle();
    }

    /// Read `key` outside insert mode.
    pub(crate) fn vim_key(
        &mut self,
        key: Key,
        ring: &mut KillRing,
        prompts: &[&str],
        width: usize,
    ) -> VimReply {
        let visual = matches!(self.vim.mode, Mode::Visual { .. });
        if key == Key::plain(KeyCode::Esc) {
            if visual {
                self.vim.mode = Mode::Normal;
            } else if self.vim.keys.is_empty() {
                return VimReply::Interrupt;
            }
            self.vim.keys.clear();
            return VimReply::Done;
        }
        let Some(vkey) = vim_key_of(key, awaits_char(&self.vim.keys), visual) else {
            // Each other key cancels an operator, with no other effect.
            if operator_pending(&self.vim.keys) {
                self.vim.keys.clear();
                return VimReply::Done;
            }
            self.vim.keys.clear();
            return VimReply::Pass;
        };
        let first = self.vim.keys.is_empty();
        self.vim.keys.push(vkey);
        match parse(&self.vim.keys, visual) {
            Parse::More => {}
            // A first key that is no vim command goes to the next step of
            // the key order.
            Parse::Bad if first => {
                self.vim.keys.clear();
                return VimReply::Pass;
            }
            Parse::Bad => self.vim.keys.clear(),
            Parse::Cmd(cmd) => {
                self.vim.keys.clear();
                self.execute(cmd, ring, prompts, width);
            }
        }
        VimReply::Done
    }

    /// Run `cmd` as one edit group, and keep it for `.` when it is a change.
    fn execute(&mut self, cmd: Cmd, ring: &mut KillRing, prompts: &[&str], width: usize) {
        let keep_col = matches!(cmd, Cmd::Move(Motion::Up | Motion::Down, _));
        let grouped = !matches!(cmd, Cmd::Undo(_) | Cmd::Redo(_));
        let extent = self.extent();
        if grouped {
            self.hold = Some(false);
        }
        self.run_cmd(cmd, ring, prompts, width);
        let changed = self.hold == Some(true);
        let what = match (cmd, extent) {
            (Cmd::Visual(visual), Some(extent)) => Repeat::Visual(visual, extent),
            _ => Repeat::Cmd(cmd),
        };
        if self.vim.mode == Mode::Insert {
            // The stay in insert mode joins the group of the command.
            self.vim.stay = Some(Stay {
                what,
                start: self.cursor,
                len: self.text.len(),
            });
        } else {
            if grouped {
                self.hold = None;
            }
            if changed && cmd.is_change() {
                self.vim.last = Some(Change {
                    what,
                    inserted: None,
                });
            }
        }
        if !keep_col {
            self.vim.col = None;
        }
    }

    /// The size of the selection of a visual mode.
    fn extent(&self) -> Option<Extent> {
        let span = self.selection()?;
        let text = &self.text;
        Some(if span.lines {
            Extent::Lines(line_of(text, span.end) - line_of(text, span.start) + 1)
        } else {
            Extent::Chars(text[span.start..span.end].graphemes(true).count())
        })
    }

    fn run_cmd(&mut self, cmd: Cmd, ring: &mut KillRing, prompts: &[&str], width: usize) {
        match cmd {
            Cmd::Move(motion, count) => self.move_cursor(motion, count, prompts, width),
            Cmd::Operate { op, count, target } => self.operate_on(op, count, target, ring),
            Cmd::Insert(at) => self.start_insert(at),
            Cmd::Subst(count) => {
                let end = advance(&self.text, self.cursor, count, self.cur_line_end());
                self.operate(Op::Change, self.char_span(self.cursor, end), ring);
            }
            Cmd::DeleteChars { back: false, count } => {
                let end = advance(&self.text, self.cursor, count, self.cur_line_end());
                self.operate(Op::Delete, self.char_span(self.cursor, end), ring);
            }
            Cmd::DeleteChars { back: true, count } => {
                let start = retreat(&self.text, self.cursor, count, self.cur_line_start());
                self.operate(Op::Delete, self.char_span(start, self.cursor), ring);
            }
            Cmd::Replace(c, count) => self.replace_chars(c, count),
            Cmd::Case(count) => {
                let start = self.cursor;
                let end = advance(&self.text, start, count, self.cur_line_end());
                let end = self.change_case(start, end);
                self.cursor = clamp(&self.text, end);
            }
            Cmd::Join(count) => self.join(count.max(2)),
            Cmd::Put { before, count } => self.put(before, count, ring),
            Cmd::Undo(count) => (0..count).for_each(|_| self.undo()),
            Cmd::Redo(count) => (0..count).for_each(|_| self.redo()),
            Cmd::Repeat(count) => self.repeat(count, ring, prompts, width),
            Cmd::Shift { right, count } => {
                let first = line_of(&self.text, self.cursor);
                self.shift(first, first + count as usize - 1, right);
            }
            Cmd::StartVisual { line } => {
                self.vim.mode = Mode::Visual {
                    anchor: self.cursor,
                    line,
                };
            }
            Cmd::Visual(visual) => self.run_visual(visual, ring),
            Cmd::SelectObject(object) => {
                if let Some((start, end)) = object_range(&self.text, self.cursor, object) {
                    self.vim.mode = Mode::Visual {
                        anchor: start,
                        line: false,
                    };
                    self.cursor = if end > start {
                        prev_grapheme(&self.text, end)
                    } else {
                        start
                    };
                }
            }
        }
    }

    fn cur_line_start(&self) -> usize {
        line_start(&self.text, self.cursor)
    }

    fn cur_line_end(&self) -> usize {
        line_end(&self.text, self.cursor)
    }

    fn char_span(&self, start: usize, end: usize) -> Span {
        Span {
            start,
            end,
            lines: false,
        }
    }

    fn move_cursor(&mut self, motion: Motion, count: Option<u32>, prompts: &[&str], width: usize) {
        let visual = matches!(self.vim.mode, Mode::Visual { .. });
        match self.motion(motion, count, false) {
            Some(hit) => self.cursor = clamp(&self.text, hit.pos),
            // `k` on the first line and `j` on the last line step in the history.
            None if !visual && matches!(motion, Motion::Up | Motion::Down) => {
                for _ in 0..count.unwrap_or(1) {
                    if motion == Motion::Up {
                        self.history_up(prompts, width);
                    } else {
                        self.history_down(prompts);
                    }
                }
            }
            None => {}
        }
    }

    /// The target of `motion` from the cursor. `None` when it cannot move.
    fn motion(&mut self, motion: Motion, count: Option<u32>, after_op: bool) -> Option<Hit> {
        let text = &self.text;
        let p = self.cursor;
        let n = count.unwrap_or(1);
        let (start, end) = (line_start(text, p), line_end(text, p));
        let exclusive = |pos| Hit {
            pos,
            kind: Kind::Exclusive,
        };
        let inclusive = |pos| Hit {
            pos,
            kind: Kind::Inclusive,
        };
        match motion {
            Motion::Left => (p > start).then(|| exclusive(retreat(text, p, n, start))),
            Motion::Right => {
                let limit = if after_op {
                    end
                } else {
                    last_char(text, start, end)
                };
                (p < limit).then(|| exclusive(advance(text, p, n, limit)))
            }
            Motion::Down | Motion::Up => {
                let line = line_of(text, p);
                let last = line_count(text) - 1;
                let target = if motion == Motion::Down {
                    line.saturating_add(n as usize).min(last)
                } else {
                    line.saturating_sub(n as usize)
                };
                if target == line {
                    return None;
                }
                let col = *self.vim.col.get_or_insert_with(|| col_of(text, start, p));
                let (s, e) = line_bounds(text, target);
                Some(Hit {
                    pos: pos_at_col(text, s, e, col),
                    kind: Kind::Linewise,
                })
            }
            Motion::WordStart { big } => {
                if p >= text.len() {
                    return None;
                }
                let mut q = p;
                for _ in 0..n {
                    q = word_start(text, q, big);
                    if q >= text.len() {
                        break;
                    }
                }
                Some(exclusive(q))
            }
            Motion::WordBack { big } => {
                if p == 0 {
                    return None;
                }
                let mut q = p;
                for _ in 0..n {
                    if q == 0 {
                        break;
                    }
                    q = word_back(text, q, big);
                }
                Some(exclusive(q))
            }
            Motion::WordEnd { big } => {
                let mut q = word_end(text, p, big)?;
                for _ in 1..n {
                    match word_end(text, q, big) {
                        Some(next) => q = next,
                        None => break,
                    }
                }
                Some(inclusive(q))
            }
            Motion::LineStart => Some(exclusive(start)),
            Motion::FirstNonBlank => Some(exclusive(first_non_blank(text, start))),
            Motion::LineEnd => {
                let line = (line_of(text, p) + n as usize - 1).min(line_count(text) - 1);
                let (s, e) = line_bounds(text, line);
                Some(inclusive(last_char(text, s, e)))
            }
            Motion::First | Motion::Last => {
                let last = line_count(text) - 1;
                let line = match count {
                    Some(n) => (n as usize - 1).min(last),
                    None if motion == Motion::First => 0,
                    None => last,
                };
                let (s, _) = line_bounds(text, line);
                Some(Hit {
                    pos: first_non_blank(text, s),
                    kind: Kind::Linewise,
                })
            }
            Motion::Find(find) => {
                self.vim.find = Some(find);
                find_char(text, p, find, n, false)
            }
            Motion::RepeatFind { reverse } => {
                let find = self.vim.find?;
                let find = if reverse { find.reversed() } else { find };
                find_char(text, p, find, n, true)
            }
            Motion::Bracket => matching_bracket(text, p).map(inclusive),
        }
    }

    /// The range of an operator with `target`. `None` cancels the operator.
    fn target_span(&mut self, op: Op, count: Option<u32>, target: Target) -> Option<Span> {
        let text = &self.text;
        let p = self.cursor;
        match target {
            Target::Line => {
                let first = line_of(text, p);
                let last = first + count.unwrap_or(1) as usize - 1;
                Some(self.line_span(first, last))
            }
            Target::Object(object) => {
                let (start, end) = object_range(text, p, object)?;
                Some(self.char_span(start, end))
            }
            Target::Motion(motion) => {
                let on_word = text[p..]
                    .graphemes(true)
                    .next()
                    .is_some_and(|g| class(g, false) != Class::Blank);
                let motion = match motion {
                    // `cw` on a word changes to the end of the word.
                    Motion::WordStart { big } if op == Op::Change && on_word => {
                        let end = word_end_from(text, p, count.unwrap_or(1), big);
                        let end = after(text, end);
                        return Some(self.char_span(p, end));
                    }
                    other => other,
                };
                let hit = self.motion(motion, count, true)?;
                Some(self.hit_span(hit, motion))
            }
        }
    }

    fn hit_span(&self, hit: Hit, motion: Motion) -> Span {
        let text = &self.text;
        let (a, b) = (self.cursor.min(hit.pos), self.cursor.max(hit.pos));
        match hit.kind {
            Kind::Linewise => self.line_span(line_of(text, a), line_of(text, b)),
            Kind::Inclusive => self.char_span(a, after(text, b)),
            Kind::Exclusive => {
                let mut b = b;
                // A word motion that ends in a later line ends at the end of
                // the line before.
                if matches!(motion, Motion::WordStart { .. }) && line_of(text, b) > line_of(text, a)
                {
                    b = line_start(text, b) - 1;
                }
                self.char_span(a, b)
            }
        }
    }

    fn line_span(&self, first: usize, last: usize) -> Span {
        let last = last.min(line_count(&self.text) - 1);
        let (start, _) = line_bounds(&self.text, first);
        let (_, end) = line_bounds(&self.text, last);
        Span {
            start,
            end,
            lines: true,
        }
    }

    fn operate_on(&mut self, op: Op, count: Option<u32>, target: Target, ring: &mut KillRing) {
        if let Some(span) = self.target_span(op, count, target) {
            self.operate(op, span, ring);
        }
    }

    /// Apply `op` to `span`, and put its text in the register.
    fn operate(&mut self, op: Op, span: Span, ring: &mut KillRing) {
        let Span { start, end, lines } = span;
        if start < end || lines {
            let mut fragment = self.fragment(start, end);
            fragment.linewise = lines;
            ring.push(fragment);
        }
        match op {
            Op::Yank => self.cursor = start,
            Op::Change => {
                self.cut(start, end);
                self.cursor = start;
                self.vim.mode = Mode::Insert;
            }
            Op::Delete if lines => self.delete_lines(start, end),
            Op::Delete => {
                self.cut(start, end);
                self.cursor = start;
            }
        }
    }

    /// Delete the full lines `start..end` with one line break.
    fn delete_lines(&mut self, start: usize, end: usize) {
        if end < self.text.len() {
            self.cut(start, end + 1);
            self.cursor = start;
        } else if start > 0 {
            self.cut(start - 1, end);
            self.cursor = line_start(&self.text, start - 1);
        } else {
            self.cut(start, end);
            self.cursor = 0;
        }
    }

    /// Remove the bytes `start..end`, in the open edit group.
    fn cut(&mut self, start: usize, end: usize) {
        if start < end {
            self.begin_edit(None);
            self.text.drain(start..end);
            self.cursor = self.cursor.min(self.text.len());
        }
    }

    /// Insert `fragment` at `at`. Return the end of the inserted text.
    fn put_at(&mut self, at: usize, fragment: &Fragment) -> usize {
        self.begin_edit(None);
        let text = self.adopt(fragment);
        self.text.insert_str(at, &text);
        at + text.len()
    }

    fn start_insert(&mut self, at: InsertAt) {
        let (start, end) = (self.cur_line_start(), self.cur_line_end());
        match at {
            InsertAt::Before => {}
            InsertAt::After => {
                if self.cursor < end {
                    self.cursor = next_grapheme(&self.text, self.cursor);
                }
            }
            InsertAt::LineStart => self.cursor = first_non_blank(&self.text, start),
            InsertAt::LineEnd => self.cursor = end,
            InsertAt::Below => {
                self.begin_edit(None);
                self.text.insert(end, '\n');
                self.cursor = end + 1;
            }
            InsertAt::Above => {
                self.begin_edit(None);
                self.text.insert(start, '\n');
                self.cursor = start;
            }
        }
        self.vim.mode = Mode::Insert;
    }

    /// `r`: replace `count` characters. A chip stays.
    fn replace_chars(&mut self, c: char, count: u32) {
        if is_chip_char(c) {
            return;
        }
        let start = self.cursor;
        let end = self.cur_line_end();
        if text_graphemes(&self.text, start, end) < count as usize {
            return;
        }
        let end = advance(&self.text, start, count, end);
        let replaced: String = self.text[start..end]
            .graphemes(true)
            .map(|g| {
                if is_chip(g) {
                    g.to_owned()
                } else {
                    c.to_string()
                }
            })
            .collect();
        self.begin_edit(None);
        self.text.replace_range(start..end, &replaced);
        self.cursor = clamp(
            &self.text,
            prev_grapheme(&self.text, start + replaced.len()),
        );
    }

    /// Change the case of each character of `start..end`. A chip stays.
    /// Return the new end.
    fn change_case(&mut self, start: usize, end: usize) -> usize {
        if start >= end {
            return end;
        }
        let changed: String = self.text[start..end]
            .chars()
            .flat_map(|c| -> Vec<char> {
                if is_chip_char(c) {
                    vec![c]
                } else if c.is_uppercase() {
                    c.to_lowercase().collect()
                } else {
                    c.to_uppercase().collect()
                }
            })
            .collect();
        if changed != self.text[start..end] {
            self.begin_edit(None);
            self.text.replace_range(start..end, &changed);
        }
        start + changed.len()
    }

    /// Join `count` lines from the cursor line.
    fn join(&mut self, count: u32) {
        for _ in 1..count {
            let end = self.cur_line_end();
            if end >= self.text.len() {
                break;
            }
            let start = self.cur_line_start();
            let rest = &self.text[end + 1..];
            let blanks = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            let next = end + 1 + blanks;
            let next_empty = next >= self.text.len() || self.text.as_bytes()[next] == b'\n';
            let ends_blank = end > start && matches!(self.text.as_bytes()[end - 1], b' ' | b'\t');
            let sep = if next_empty || ends_blank { "" } else { " " };
            self.begin_edit(None);
            self.text.replace_range(end..next, sep);
            self.cursor = end;
        }
        self.cursor = clamp(&self.text, self.cursor);
    }

    /// `p` and `P`.
    fn put(&mut self, before: bool, count: u32, ring: &KillRing) {
        let Some(entry) = ring.get(0) else {
            return;
        };
        let repeated =
            |sep: &str| -> String { vec![entry.text.as_str(); count as usize].join(sep) };
        if entry.linewise {
            let body = repeated("\n");
            let (text, at) = if before {
                (format!("{body}\n"), self.cur_line_start())
            } else {
                (format!("\n{body}"), self.cur_line_end())
            };
            let fragment = Fragment {
                text,
                ..entry.clone()
            };
            self.put_at(at, &fragment);
            let line = if before { at } else { at + 1 };
            self.cursor = first_non_blank(&self.text, line);
        } else {
            let fragment = Fragment {
                text: repeated(""),
                ..entry.clone()
            };
            let at = if before || self.cursor >= self.cur_line_end() {
                self.cursor
            } else {
                next_grapheme(&self.text, self.cursor)
            };
            let end = self.put_at(at, &fragment);
            self.cursor = prev_grapheme(&self.text, end).max(at);
        }
    }

    /// `>>` and `<<` on the lines `first..=last`.
    fn shift(&mut self, first: usize, last: usize, right: bool) {
        let last = last.min(line_count(&self.text) - 1);
        for line in (first..=last).rev() {
            let (start, _) = line_bounds(&self.text, line);
            if right {
                self.begin_edit(None);
                self.text.insert_str(start, INDENT);
            } else {
                let spaces = self.text[start..]
                    .bytes()
                    .take(INDENT.len())
                    .take_while(|b| *b == b' ')
                    .count();
                self.cut(start, start + spaces);
            }
        }
        let (start, _) = line_bounds(&self.text, first);
        self.cursor = first_non_blank(&self.text, start);
    }

    /// The selection of a visual mode, with its two ends included.
    fn selection(&self) -> Option<Span> {
        let Mode::Visual { anchor, line } = self.vim.mode else {
            return None;
        };
        let text = &self.text;
        let (a, b) = (anchor.min(self.cursor), anchor.max(self.cursor));
        Some(if line {
            self.line_span(line_of(text, a), line_of(text, b))
        } else {
            let end = match text.as_bytes().get(b) {
                None => b,
                Some(b'\n') => b + 1,
                Some(_) => next_grapheme(text, b),
            };
            self.char_span(a, end)
        })
    }

    fn run_visual(&mut self, cmd: VisualCmd, ring: &mut KillRing) {
        let Some(span) = self.selection() else {
            return;
        };
        let Mode::Visual { anchor, line } = self.vim.mode else {
            return;
        };
        let text = &self.text;
        // The lines of the two ends. The end of a span can be after the line
        // break of an empty line.
        let (first, last) = (
            line_of(text, anchor.min(self.cursor)),
            line_of(text, anchor.max(self.cursor)),
        );
        self.vim.mode = Mode::Normal;
        match cmd {
            VisualCmd::Delete => self.operate(Op::Delete, span, ring),
            VisualCmd::Change => self.operate(Op::Change, span, ring),
            VisualCmd::Yank => self.operate(Op::Yank, span, ring),
            VisualCmd::Indent | VisualCmd::Outdent => {
                self.shift(first, last, cmd == VisualCmd::Indent);
            }
            VisualCmd::Case => {
                self.change_case(span.start, span.end);
                self.cursor = span.start;
            }
            VisualCmd::Join => {
                self.cursor = span.start;
                let lines = u32::try_from(last - first + 1).unwrap_or(MAX_COUNT);
                self.join(lines.max(2));
            }
            VisualCmd::Put => {
                let Some(entry) = ring.get(0).cloned() else {
                    return;
                };
                let mut replaced = self.fragment(span.start, span.end);
                replaced.linewise = span.lines;
                self.cut(span.start, span.end);
                let fragment = if entry.linewise && !span.lines {
                    Fragment {
                        text: format!("\n{}\n", entry.text),
                        ..entry
                    }
                } else {
                    entry
                };
                let end = self.put_at(span.start, &fragment);
                self.cursor = prev_grapheme(&self.text, end).max(span.start);
                ring.push(replaced);
            }
            VisualCmd::OtherEnd => {
                self.vim.mode = Mode::Visual {
                    anchor: self.cursor,
                    line,
                };
                self.cursor = anchor;
            }
            VisualCmd::Char | VisualCmd::Line => {
                let to_line = cmd == VisualCmd::Line;
                if line != to_line {
                    self.vim.mode = Mode::Visual {
                        anchor,
                        line: to_line,
                    };
                }
            }
        }
    }

    /// `.`: repeat the last change at the cursor.
    fn repeat(&mut self, count: Option<u32>, ring: &mut KillRing, prompts: &[&str], width: usize) {
        let Some(mut change) = self.vim.last.clone() else {
            return;
        };
        match change.what {
            Repeat::Cmd(cmd) => {
                let cmd = count.map_or(cmd, |count| cmd.with_count(count));
                change.what = Repeat::Cmd(cmd);
                self.run_cmd(cmd, ring, prompts, width);
            }
            Repeat::Visual(cmd, extent) => {
                let anchor = self.cursor;
                let line = matches!(extent, Extent::Lines(_));
                match extent {
                    Extent::Chars(n) => {
                        let steps = u32::try_from(n.saturating_sub(1)).unwrap_or(MAX_COUNT);
                        self.cursor = advance(&self.text, anchor, steps, self.text.len());
                    }
                    Extent::Lines(n) => {
                        let target = line_of(&self.text, anchor) + n - 1;
                        let target = target.min(line_count(&self.text) - 1);
                        self.cursor = line_bounds(&self.text, target).0;
                    }
                }
                self.vim.mode = Mode::Visual { anchor, line };
                self.run_visual(cmd, ring);
            }
        }
        if self.vim.mode == Mode::Insert {
            if let Some(inserted) = &change.inserted {
                self.cursor = self.put_at(self.cursor, inserted);
            }
            self.leave_insert();
            self.hold = Some(true);
        }
        self.vim.last = Some(change);
    }
}

fn is_chip(grapheme: &str) -> bool {
    grapheme.chars().next().is_some_and(is_chip_char)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Punct,
    Chip,
}

fn class(grapheme: &str, big: bool) -> Class {
    match grapheme.chars().next() {
        None => Class::Blank,
        Some(c) if is_chip_char(c) => Class::Chip,
        Some(c) if c.is_whitespace() => Class::Blank,
        Some(_) if big => Class::Word,
        Some(c) if c.is_alphanumeric() || c == '_' => Class::Word,
        Some(_) => Class::Punct,
    }
}

/// The grapheme at `pos`.
fn at(text: &str, pos: usize) -> &str {
    &text[pos..next_grapheme(text, pos)]
}

/// Whether `a` and `b` are in one word. A chip is a word of its own.
fn same_word(a: Class, b: Class) -> bool {
    a == b && a != Class::Chip
}

/// The end of the run of `class` that starts at `pos`.
fn run_end(text: &str, mut pos: usize, limit: usize, big: bool) -> usize {
    let first = class(at(text, pos), big);
    pos = next_grapheme(text, pos);
    while pos < limit && same_word(class(at(text, pos), big), first) {
        pos = next_grapheme(text, pos);
    }
    pos
}

/// The start of the run that has the grapheme at `pos`.
fn run_start(text: &str, mut pos: usize, limit: usize, big: bool) -> usize {
    let first = class(at(text, pos), big);
    while pos > limit {
        let prev = prev_grapheme(text, pos);
        if !same_word(class(at(text, prev), big), first) {
            break;
        }
        pos = prev;
    }
    pos
}

fn is_empty_line(text: &str, pos: usize) -> bool {
    line_start(text, pos) == pos && line_end(text, pos) == pos
}

/// `w`: the start of the next word, or the end of the draft.
fn word_start(text: &str, mut pos: usize, big: bool) -> usize {
    let len = text.len();
    if text.as_bytes().get(pos) == Some(&b'\n') {
        pos += 1;
        if pos < len && is_empty_line(text, pos) {
            return pos;
        }
    } else if class(at(text, pos), big) != Class::Blank {
        pos = run_end(text, pos, len, big);
    }
    while pos < len {
        if text.as_bytes()[pos] == b'\n' {
            pos += 1;
            if is_empty_line(text, pos) {
                return pos;
            }
            continue;
        }
        if class(at(text, pos), big) != Class::Blank {
            return pos;
        }
        pos = next_grapheme(text, pos);
    }
    len
}

/// `b`: the start of the word under the cursor or of the word before.
fn word_back(text: &str, pos: usize, big: bool) -> usize {
    let mut pos = prev_grapheme(text, pos);
    loop {
        if text.as_bytes().get(pos) == Some(&b'\n') {
            if is_empty_line(text, pos) || pos == 0 {
                return pos;
            }
        } else if class(at(text, pos), big) != Class::Blank {
            break;
        }
        if pos == 0 {
            return 0;
        }
        pos = prev_grapheme(text, pos);
    }
    run_start(text, pos, 0, big)
}

/// `e`: the end of the word after `pos`. `None` with no word after it.
fn word_end(text: &str, pos: usize, big: bool) -> Option<usize> {
    let len = text.len();
    let mut pos = next_grapheme(text, pos);
    while pos < len && class(at(text, pos), big) == Class::Blank {
        pos = next_grapheme(text, pos);
    }
    (pos < len).then(|| prev_grapheme(text, run_end(text, pos, len, big)))
}

/// The end of the word under `pos`, then of `count - 1` words after it.
fn word_end_from(text: &str, pos: usize, count: u32, big: bool) -> usize {
    let mut end = prev_grapheme(text, run_end(text, pos, text.len(), big));
    for _ in 1..count {
        match word_end(text, end, big) {
            Some(next) => end = next,
            None => break,
        }
    }
    end
}

fn find_char(text: &str, pos: usize, find: Find, count: u32, repeat: bool) -> Option<Hit> {
    let (start, end) = (line_start(text, pos), line_end(text, pos));
    let mut buf = [0; 4];
    let wanted = find.c.encode_utf8(&mut buf);
    let till = matches!(find.kind, FindKind::Till | FindKind::BackTill);
    let skip = usize::from(repeat && till);
    let found = match find.kind {
        FindKind::To | FindKind::Till => text[pos..end]
            .grapheme_indices(true)
            .skip(1 + skip)
            .filter(|(_, g)| *g == wanted)
            .nth(count as usize - 1)
            .map(|(i, _)| pos + i)?,
        FindKind::BackTo | FindKind::BackTill => text[start..pos]
            .grapheme_indices(true)
            .rev()
            .skip(skip)
            .filter(|(_, g)| *g == wanted)
            .nth(count as usize - 1)
            .map(|(i, _)| start + i)?,
    };
    Some(match find.kind {
        FindKind::To => Hit {
            pos: found,
            kind: Kind::Inclusive,
        },
        FindKind::Till => Hit {
            pos: prev_grapheme(text, found).max(pos),
            kind: Kind::Inclusive,
        },
        FindKind::BackTo => Hit {
            pos: found,
            kind: Kind::Exclusive,
        },
        FindKind::BackTill => Hit {
            pos: next_grapheme(text, found).min(pos),
            kind: Kind::Exclusive,
        },
    })
}

const BRACKETS: [(u8, u8); 3] = [(b'(', b')'), (b'[', b']'), (b'{', b'}')];

/// `%`: the bracket that matches the bracket under the cursor or the next
/// bracket of the line.
fn matching_bracket(text: &str, pos: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let end = line_end(text, pos);
    let is_bracket = |b: &u8| BRACKETS.iter().any(|(o, c)| b == o || b == c);
    let at = pos + bytes[pos..end].iter().position(is_bracket)?;
    let b = bytes[at];
    let (open, close) = *BRACKETS.iter().find(|(o, c)| b == *o || b == *c)?;
    if b == open {
        find_close(bytes, at + 1, open, close)
    } else {
        find_open(bytes, at, open, close)
    }
}

/// The close bracket that ends the pair open before `from`.
fn find_close(bytes: &[u8], from: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in bytes.iter().enumerate().skip(from) {
        if *b == open {
            depth += 1;
        } else if *b == close {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

/// The open bracket of the pair that holds the bytes before `before`.
fn find_open(bytes: &[u8], before: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for i in (0..before).rev() {
        if bytes[i] == close {
            depth += 1;
        } else if bytes[i] == open {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

/// The byte range of a text object at `pos`.
fn object_range(text: &str, pos: usize, object: Object) -> Option<(usize, usize)> {
    match object.kind {
        ObjectKind::Word { big } => word_object(text, pos, big, object.inner),
        ObjectKind::Quote(quote) => quote_object(text, pos, quote, object.inner),
        ObjectKind::Bracket(open, close) => {
            let bytes = text.as_bytes();
            let o = match bytes.get(pos) {
                Some(b) if *b == open => pos,
                Some(b) if *b == close => find_open(bytes, pos, open, close)?,
                _ => find_open(bytes, pos, open, close)?,
            };
            let c = find_close(bytes, o + 1, open, close)?;
            Some(if object.inner { (o + 1, c) } else { (o, c + 1) })
        }
    }
}

fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t')
}

/// The blanks after `end` in the line, else the blanks before `start`.
fn with_blanks(text: &str, start: usize, end: usize) -> (usize, usize) {
    let bytes = text.as_bytes();
    let (line_start, line_end) = (line_start(text, start), line_end(text, end));
    let mut after = end;
    while after < line_end && is_blank(bytes[after]) {
        after += 1;
    }
    if after > end {
        return (start, after);
    }
    let mut before = start;
    while before > line_start && is_blank(bytes[before - 1]) {
        before -= 1;
    }
    (before, end)
}

fn word_object(text: &str, pos: usize, big: bool, inner: bool) -> Option<(usize, usize)> {
    let (start, end) = (line_start(text, pos), line_end(text, pos));
    if start == end {
        return None;
    }
    let pos = pos.min(last_char(text, start, end));
    let a = run_start(text, pos, start, big);
    let b = run_end(text, pos, end, big);
    if inner {
        return Some((a, b));
    }
    if class(at(text, pos), big) == Class::Blank {
        let b = if b < end {
            run_end(text, b, end, big)
        } else {
            b
        };
        return Some((a, b));
    }
    Some(with_blanks(text, a, b))
}

fn quote_object(text: &str, pos: usize, quote: u8, inner: bool) -> Option<(usize, usize)> {
    let (start, end) = (line_start(text, pos), line_end(text, pos));
    let quotes: Vec<usize> = text.as_bytes()[start..end]
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == quote)
        .map(|(i, _)| start + i)
        .collect();
    let pairs: Vec<(usize, usize)> = quotes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[a, b]| (*a, *b))
        .collect();
    let (a, b) = pairs
        .iter()
        .find(|(a, b)| *a <= pos && pos <= *b)
        .or_else(|| pairs.iter().find(|(a, _)| *a > pos))
        .copied()?;
    Some(if inner {
        (a + 1, b)
    } else {
        with_blanks(text, a, b + 1)
    })
}

/// The index of the line of `pos`, from 0.
fn line_of(text: &str, pos: usize) -> usize {
    text.as_bytes()[..pos]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
}

fn line_count(text: &str) -> usize {
    text.as_bytes().iter().filter(|b| **b == b'\n').count() + 1
}

/// The start and the end of the line `index`.
fn line_bounds(text: &str, index: usize) -> (usize, usize) {
    let start = if index == 0 {
        0
    } else {
        text.match_indices('\n')
            .nth(index - 1)
            .map_or(text.len(), |(i, _)| i + 1)
    };
    (start, line_end(text, start))
}

/// The last character of the line `start..end`, or `start` in an empty line.
fn last_char(text: &str, start: usize, end: usize) -> usize {
    if end > start {
        prev_grapheme(text, end)
    } else {
        start
    }
}

/// The first character of the line at `start` that is not white space.
fn first_non_blank(text: &str, start: usize) -> usize {
    let end = line_end(text, start);
    let blanks = text.as_bytes()[start..end]
        .iter()
        .take_while(|b| is_blank(**b))
        .count();
    let pos = start + blanks;
    if pos >= end {
        last_char(text, start, end)
    } else {
        pos
    }
}

/// The byte after the grapheme at `pos`. A line break is not part of a
/// range that ends on it.
fn after(text: &str, pos: usize) -> usize {
    match text.as_bytes().get(pos) {
        None | Some(b'\n') => pos,
        Some(_) => next_grapheme(text, pos),
    }
}

/// `pos` on the start of a grapheme of `text`, or at its end.
fn snap(text: &str, pos: usize) -> usize {
    let mut pos = pos.min(text.len());
    while !text.is_char_boundary(pos) {
        pos -= 1;
    }
    if pos == text.len() {
        return pos;
    }
    prev_grapheme(text, next_grapheme(text, pos))
}

/// Keep `pos` on a character of its line, as outside insert mode.
fn clamp(text: &str, pos: usize) -> usize {
    let (start, end) = (line_start(text, pos), line_end(text, pos));
    if pos >= end {
        last_char(text, start, end)
    } else {
        pos
    }
}

fn col_of(text: &str, start: usize, pos: usize) -> usize {
    text[start..pos].graphemes(true).count()
}

fn pos_at_col(text: &str, start: usize, end: usize, col: usize) -> usize {
    let steps = u32::try_from(col).unwrap_or(u32::MAX);
    advance(text, start, steps, last_char(text, start, end))
}

/// The number of graphemes of `start..end`.
fn text_graphemes(text: &str, start: usize, end: usize) -> usize {
    text[start..end].graphemes(true).count()
}

/// `count` graphemes after `pos`, at most `limit`.
fn advance(text: &str, mut pos: usize, count: u32, limit: usize) -> usize {
    for _ in 0..count {
        if pos >= limit {
            break;
        }
        pos = next_grapheme(text, pos);
    }
    pos
}

/// `count` graphemes before `pos`, at least `limit`.
fn retreat(text: &str, mut pos: usize, count: u32, limit: usize) -> usize {
    for _ in 0..count {
        if pos <= limit {
            break;
        }
        pos = prev_grapheme(text, pos);
    }
    pos
}
