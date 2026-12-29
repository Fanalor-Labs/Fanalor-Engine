//! An Android app's clipboard: a text of its own. The system's is behind its
//! Java interface, which nothing here calls yet.

use std::sync::Arc;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

/// What was last put on it.
#[derive(Default)]
pub(super) struct Store(Option<String>);

/// Never the text, which may be a password.
impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the app's own")
    }
}

pub(super) fn open(_window: &Arc<Window>, _event_loop: &ActiveEventLoop) -> Store {
    Store::default()
}

impl Store {
    pub(super) fn text(&mut self) -> Option<String> {
        self.0.clone()
    }

    pub(super) fn set_text(&mut self, text: &str, _secret: bool) -> bool {
        self.0 = Some(text.to_owned());
        true
    }
}
