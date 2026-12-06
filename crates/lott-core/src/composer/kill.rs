//! The kill ring.

use std::collections::VecDeque;
use std::sync::Arc;

use super::chip::Chip;

/// The number of kills that the ring keeps.
pub const KILL_RING_SIZE: usize = 10;

/// A piece of a draft: text with the chips that its chip characters stand for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fragment {
    pub(super) text: String,
    pub(super) chips: Vec<(char, Arc<Chip>)>,
}

/// The newest kills of the run, for all sessions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KillRing {
    /// The newest entry first.
    entries: VecDeque<Fragment>,
}

impl KillRing {
    /// Add a kill. A full ring drops its oldest entry.
    pub fn push(&mut self, fragment: Fragment) {
        self.entries.push_front(fragment);
        self.entries.truncate(KILL_RING_SIZE);
    }

    /// The entry `index` places before the newest one.
    pub fn get(&self, index: usize) -> Option<&Fragment> {
        self.entries.get(index)
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the ring has no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
