//! How much a text field keeps to itself, by the marks beside it.

use fanalor_ecs::{Entity, World};

use super::{UiHiddenText, UiSecretCopy};

/// What a field's marks have its keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Privacy {
    /// No mark: its text is copied as any text.
    Open,
    /// [`UiSecretCopy`]: copied as a secret.
    SecretCopy,
    /// [`UiHiddenText`]: neither copied nor cut, whether its copies are
    /// secret or not, and one word to the keys that go by words.
    Hidden,
}

impl Privacy {
    /// What `field`'s marks ask for.
    pub(crate) fn of(world: &World, field: Entity) -> Self {
        if world.get::<UiHiddenText>(field).is_some() {
            Self::Hidden
        } else if world.get::<UiSecretCopy>(field).is_some() {
            Self::SecretCopy
        } else {
            Self::Open
        }
    }
}
