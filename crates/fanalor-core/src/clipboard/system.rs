//! The desktop's clipboard behind one connection: made when it is first
//! used, kept while the game runs, its failures said once.

/// A connection to a desktop's clipboard.
pub(super) trait Connection {
    /// The text on it, or `None` when it holds no text.
    fn read(&mut self) -> Result<Option<String>, String>;

    /// Puts `text` on it; `secret`, kept out of histories where it can be.
    fn write(&mut self, text: &str, secret: bool) -> Result<(), String>;
}

type Connect = fn() -> Result<Box<dyn Connection>, String>;

/// The system's clipboard, connected to when it is first used.
///
/// Kept from then on: on X11 and Wayland the program that copied answers
/// every paste, so letting go of the connection would empty the clipboard.
pub(super) struct Store {
    connect: Connect,
    connection: Option<Box<dyn Connection>>,
    /// Whether a read's last failure was said, and none has worked since.
    said_read: bool,
    /// The same of a write's: a copy that works says nothing of a paste
    /// that still hangs.
    said_write: bool,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("connected", &self.connection.is_some())
            .field("said_read", &self.said_read)
            .field("said_write", &self.said_write)
            .finish()
    }
}

impl Store {
    /// The clipboard `connect` reaches, when it is first used.
    pub(super) fn lazy(connect: Connect) -> Self {
        Self {
            connect,
            connection: None,
            said_read: false,
            said_write: false,
        }
    }

    /// One already connected; `connect` is not needed.
    #[cfg(target_os = "linux")]
    pub(super) fn connected(connection: Box<dyn Connection>, connect: Connect) -> Self {
        Self {
            connection: Some(connection),
            ..Self::lazy(connect)
        }
    }

    pub(super) fn text(&mut self) -> Option<String> {
        let read = self.connection().and_then(|c| c.read());
        answer("read", &mut self.said_read, read).flatten()
    }

    pub(super) fn set_text(&mut self, text: &str, secret: bool) -> bool {
        let written = self.connection().and_then(|c| c.write(text, secret));
        answer("written", &mut self.said_write, written).is_some()
    }

    fn connection(&mut self) -> Result<&mut dyn Connection, String> {
        if self.connection.is_none() {
            self.connection = Some((self.connect)()?);
        }
        match self.connection.as_deref_mut() {
            Some(connection) => Ok(connection),
            None => Err("not connected".to_owned()),
        }
    }
}

/// `result`, its failure logged once — `said` — until one works again: a
/// game asking every frame does not fill the log.
fn answer<T>(done: &str, said: &mut bool, result: Result<T, String>) -> Option<T> {
    match result {
        Ok(value) => {
            *said = false;
            Some(value)
        }
        Err(error) => {
            if !std::mem::replace(said, true) {
                log::warn!("the system's clipboard could not be {done}: {error}");
            }
            None
        }
    }
}

#[cfg(test)]
mod tests;
