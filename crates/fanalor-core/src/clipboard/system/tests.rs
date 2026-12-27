use std::cell::Cell;

use super::*;

thread_local! {
    /// Connections made by this test.
    static MADE: Cell<usize> = const { Cell::new(0) };
    /// Whether the display answers.
    static UP: Cell<bool> = const { Cell::new(true) };
}

/// A clipboard that answers while `UP`.
#[derive(Default)]
struct Fake(Option<String>);

fn up() -> Result<(), String> {
    match UP.get() {
        true => Ok(()),
        false => Err("busy".to_owned()),
    }
}

impl Connection for Fake {
    fn read(&mut self) -> Result<Option<String>, String> {
        up().map(|()| self.0.clone())
    }

    fn write(&mut self, text: &str, secret: bool) -> Result<(), String> {
        up()?;
        self.0 = Some(format!("{text}{}", if secret { " (secret)" } else { "" }));
        Ok(())
    }
}

fn connect() -> Result<Box<dyn Connection>, String> {
    up()?;
    MADE.set(MADE.get() + 1);
    Ok(Box::<Fake>::default())
}

#[test]
fn it_connects_when_first_used_and_keeps_the_connection() {
    let mut store = Store::lazy(connect);
    assert_eq!(MADE.get(), 0, "nothing asked for yet");
    assert_eq!(store.text(), None);
    assert!(store.set_text("invite", false));
    assert_eq!(store.text().as_deref(), Some("invite"));
    assert!(store.set_text("key", true));
    assert_eq!(store.text().as_deref(), Some("key (secret)"));
    assert_eq!(MADE.get(), 1);
}

#[test]
fn no_display_reads_as_none_refuses_a_copy_and_is_said_once() {
    UP.set(false);
    let mut store = Store::lazy(connect);
    assert_eq!(store.text(), None);
    assert!(store.said_read && !store.said_write);
    assert!(!store.set_text("invite", false));
    assert!(store.said_write);
    assert_eq!(MADE.get(), 0);
    // It came up: connected to then, and a failure after it is said again.
    UP.set(true);
    assert!(store.set_text("invite", false));
    assert!(!store.said_write && store.said_read, "a copy is no read");
    UP.set(false);
    assert_eq!(store.text(), None, "busy: not the text of before");
    assert!(store.said_read);
    UP.set(true);
    assert_eq!(store.text().as_deref(), Some("invite"));
    assert!(!store.said_read);
    assert_eq!(MADE.get(), 1, "the connection outlives a failure");
}

/// A secret copied from a text field reaches the system as one: the field
/// knows the clipboard by its trait alone.
#[test]
fn a_field_s_secret_reaches_the_system_as_one() {
    use fanalor_scene::ui::UiClipboard;

    let mut clipboard = crate::clipboard::Clipboard {
        store: crate::clipboard::Store::Platform(Store::lazy(connect)),
    };
    let field: &mut dyn UiClipboard = &mut clipboard;
    assert!(field.set_secret_text("key"));
    assert_eq!(field.text().as_deref(), Some("key (secret)"));
    assert!(field.set_text("name"));
    assert_eq!(field.text().as_deref(), Some("name"));
}
