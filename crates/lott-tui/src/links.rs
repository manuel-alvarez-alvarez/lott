//! OSC 8 hyperlinks. Ratatui has no hyperlinks, so the draw of a frame
//! records the cells of each link, and the backend writes the sequences
//! around the cells that it writes.

use std::cell::RefCell;
use std::io::{self, Stdout, Write};

use lott_core::transcript::LinkId;
use ratatui::backend::{Backend, ClearType, CrosstermBackend, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Size};

/// The cells of one link on one row: `from` up to, but not with, `to`.
#[derive(Clone, Copy, Debug)]
struct Run {
    row: u16,
    from: u16,
    to: u16,
    link: LinkId,
}

thread_local! {
    /// The links of the frame that the view draws on this thread.
    static RUNS: RefCell<Vec<Run>> = const { RefCell::new(Vec::new()) };
}

/// Forget the links of the last frame.
pub(crate) fn clear() {
    RUNS.with_borrow_mut(Vec::clear);
}

/// Record that the cells `from..to` of `row` show `link`.
pub(crate) fn record(row: u16, from: u16, to: u16, link: LinkId) {
    if from < to {
        RUNS.with_borrow_mut(|runs| {
            runs.push(Run {
                row,
                from,
                to,
                link,
            })
        });
    }
}

fn link_at(x: u16, y: u16) -> Option<LinkId> {
    RUNS.with_borrow(|runs| {
        runs.iter()
            .find(|run| run.row == y && (run.from..run.to).contains(&x))
            .map(|run| run.link)
    })
}

/// The backend of the terminal: the Crossterm backend, with the OSC 8
/// sequences around the cells of each link.
pub struct LinkBackend {
    inner: CrosstermBackend<Stdout>,
}

impl LinkBackend {
    pub(crate) fn new() -> Self {
        LinkBackend {
            inner: CrosstermBackend::new(io::stdout()),
        }
    }
}

impl Backend for LinkBackend {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        let mut group: Vec<(u16, u16, &'a Cell)> = Vec::new();
        let mut current: Option<LinkId> = None;
        for (x, y, cell) in content {
            let link = link_at(x, y);
            // A link on more than one row has its own sequence on each row.
            let new_row = group.last().is_some_and(|&(_, last_y, _)| last_y != y);
            if link != current || (link.is_some() && new_row) {
                self.write_group(&mut group, current)?;
                current = link;
            }
            group.push((x, y, cell));
        }
        self.write_group(&mut group, current)
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.inner.set_cursor_position(position)
    }

    fn clear(&mut self) -> io::Result<()> {
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> io::Result<Size> {
        self.inner.size()
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> io::Result<()> {
        Backend::flush(&mut self.inner)
    }
}

impl LinkBackend {
    /// Write the cells of `group`, inside one hyperlink when `link` is set.
    fn write_group(
        &mut self,
        group: &mut Vec<(u16, u16, &Cell)>,
        link: Option<LinkId>,
    ) -> io::Result<()> {
        if group.is_empty() {
            return Ok(());
        }
        let cells = std::mem::take(group);
        if let Some(link) = link {
            // Both writes go to the same standard output, in order.
            let mut out = io::stdout().lock();
            write!(out, "\x1b]8;id={};{}\x1b\\", link.number(), link.target())?;
        }
        // The bytes come from `sgr`, so that an ANSI colour has its own code.
        let bytes = crate::sgr::encode(cells.into_iter());
        io::stdout().lock().write_all(&bytes)?;
        if link.is_some() {
            // A hyperlink ends before the next cell, and a style stays on.
            let mut out = io::stdout().lock();
            write!(out, "\x1b]8;;\x1b\\")?;
        }
        Ok(())
    }
}
