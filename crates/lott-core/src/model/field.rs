//! The three states of a field of an update.

/// One field of an update.
///
/// An adapter maps each wire field to one of these states. In ACP v1, only
/// the patch fields of the protocol can be [`Field::Clear`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Field<T> {
    /// The update does not give the field. The stored value stays.
    #[default]
    Keep,
    /// The update clears the field.
    Clear,
    /// The update replaces the field with this value.
    Value(T),
}

impl<T> Field<T> {
    /// Apply the field to a value that can be absent.
    pub(crate) fn apply(self, slot: &mut Option<T>) {
        match self {
            Field::Keep => {}
            Field::Clear => *slot = None,
            Field::Value(value) => *slot = Some(value),
        }
    }

    /// Apply the field to a value that has a default. A clear sets the default.
    pub(crate) fn apply_or(self, slot: &mut T, cleared: T) {
        match self {
            Field::Keep => {}
            Field::Clear => *slot = cleared,
            Field::Value(value) => *slot = value,
        }
    }
}

impl<T> Field<Vec<T>> {
    /// Apply the field to a list. A value replaces the whole list. A clear empties it.
    pub(crate) fn apply_list(self, slot: &mut Vec<T>) {
        self.apply_or(slot, Vec::new());
    }
}
