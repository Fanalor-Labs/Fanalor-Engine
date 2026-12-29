//! The mark of a text field whose copies are secret.

/// What is copied or cut from this entity's
/// [`UiTextField`](super::UiTextField) is a secret — a key, a password — put
/// on the clipboard as `tick.clipboard.set_secret_text` does: kept out of
/// the system's clipboard history and its cloud where there is a way to ask
/// for that.
///
/// It is about the copy alone. The field still shows its text —
/// [`UiHiddenText`](super::UiHiddenText) hides it, and then nothing is
/// copied at all — and any program can read a copied secret until something
/// else is copied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UiSecretCopy;

impl UiSecretCopy {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "UiSecretCopy";
}
