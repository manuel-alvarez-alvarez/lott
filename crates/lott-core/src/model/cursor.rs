//! The session cursors of the agent: the places where `lott` can fork a session.

use super::content::{CompactionId, CursorId, MessageId, ToolCallId};
use super::field::Field;
use super::session::Session;
use super::timeline::{ItemKey, MessageKind};

/// The entity that the anchor of a cursor names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorEntity {
    UserMessage(MessageId),
    AgentMessage(MessageId),
    AgentThought(MessageId),
    SessionMessage(MessageId),
    ToolCall(ToolCallId),
    Compaction(CompactionId),
    /// An anchor type that `lott` does not know. `lott` does not guess its place.
    Unknown,
}

impl AnchorEntity {
    /// The key of the timeline item that the entity names.
    fn key(&self) -> Option<ItemKey> {
        Some(match self {
            AnchorEntity::UserMessage(id) => ItemKey::Message(MessageKind::User, id.clone()),
            AnchorEntity::AgentMessage(id) => ItemKey::Message(MessageKind::Agent, id.clone()),
            AnchorEntity::AgentThought(id) => ItemKey::Message(MessageKind::Thought, id.clone()),
            AnchorEntity::SessionMessage(id) => ItemKey::SessionMessage(id.clone()),
            AnchorEntity::ToolCall(id) => ItemKey::ToolCall(id.clone()),
            AnchorEntity::Compaction(id) => ItemKey::Compaction(id.clone()),
            AnchorEntity::Unknown => return None,
        })
    }
}

/// On which side of its entity a cursor is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorPosition {
    Before,
    After,
    /// A position that `lott` does not know.
    Other,
}

/// Where a cursor is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorAnchor {
    pub entity: AnchorEntity,
    pub position: AnchorPosition,
}

/// A cursor of a session. Its anchor does not change after the first update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub id: CursorId,
    pub anchor: CursorAnchor,
    /// The agent lets `lott` fork the session at this cursor.
    pub forkable: bool,
}

/// An update of a cursor. An unknown ID with an anchor makes the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorUpdate {
    pub id: CursorId,
    pub anchor: Option<CursorAnchor>,
    /// Whether the capabilities have a `fork` object. A clear removes all
    /// capabilities, so it is the same as `Value(false)`.
    pub forkable: Field<bool>,
}

/// The cursor that the item at a place shows, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForkPoint {
    pub cursor: CursorId,
    pub position: AnchorPosition,
}

pub(super) fn apply(cursors: &mut Vec<Cursor>, update: CursorUpdate) {
    let forkable = |field: Field<bool>, old: bool| match field {
        Field::Keep => old,
        Field::Clear => false,
        Field::Value(value) => value,
    };
    if let Some(cursor) = cursors.iter_mut().find(|cursor| cursor.id == update.id) {
        cursor.forkable = forkable(update.forkable, cursor.forkable);
    } else if let Some(anchor) = update.anchor {
        cursors.push(Cursor {
            id: update.id,
            anchor,
            forkable: forkable(update.forkable, false),
        });
    }
}

impl Session {
    /// The fork point of the item at `place`: its forkable cursor with the
    /// position `after`, and then the first announced. An item with no
    /// usable cursor has none.
    pub fn fork_point(&self, place: usize) -> Option<ForkPoint> {
        let mut found: Option<&Cursor> = None;
        for cursor in &self.cursors {
            if !cursor.forkable
                || !matches!(
                    cursor.anchor.position,
                    AnchorPosition::Before | AnchorPosition::After
                )
                || cursor
                    .anchor
                    .entity
                    .key()
                    .and_then(|key| self.timeline.place_of(&key))
                    != Some(place)
            {
                continue;
            }
            let better = match found {
                None => true,
                Some(old) => {
                    old.anchor.position == AnchorPosition::Before
                        && cursor.anchor.position == AnchorPosition::After
                }
            };
            if better {
                found = Some(cursor);
            }
        }
        found.map(|cursor| ForkPoint {
            cursor: cursor.id.clone(),
            position: cursor.anchor.position,
        })
    }
}
