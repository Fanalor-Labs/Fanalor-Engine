//! Reads that cannot hold the frame: asked of a thread of their own, and
//! given up on after a deadline.
//!
//! On X11 and Wayland a paste is answered by the program that copied, and
//! one that hangs answers nothing: `arboard` waits 4 s for each of six
//! formats, `smithay-clipboard` for ever.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::Duration;

use super::system::Connection;

/// How long a frame waits for the clipboard's text. A program that is well
/// answers in milliseconds; a second is time for one that is busy.
const PATIENCE: Duration = Duration::from_secs(1);

type Read = Result<Option<String>, String>;

/// A connection read through on a thread of its own.
pub(super) struct Patient {
    /// Before `writer`, so dropped before it: the last of `arboard`'s
    /// connections to go is what hands the text to a clipboard manager.
    thread: Thread,
    writer: Option<Box<dyn Connection>>,
}

impl Patient {
    /// Reads through what `connect` makes, called on the reading thread:
    /// now, and at each use while it fails. Writes through `writer`, which a
    /// read that hangs does not hold up; or, without one, through the same
    /// connection, which it does: a write is refused meanwhile.
    pub(super) fn new(
        writer: Option<Box<dyn Connection>>,
        connect: impl Fn() -> Result<Box<dyn Connection>, String> + Send + 'static,
    ) -> Result<Self, String> {
        Ok(Self {
            thread: Thread::start(connect, PATIENCE)?,
            writer,
        })
    }
}

impl Connection for Patient {
    fn read(&mut self) -> Read {
        self.thread.read()
    }

    fn write(&mut self, text: &str, secret: bool) -> Result<(), String> {
        match &mut self.writer {
            Some(writer) => writer.write(text, secret),
            None => self.thread.write(text, secret),
        }
    }
}

/// What the reading thread is asked.
enum Ask {
    /// To read, and where to answer.
    Read(Sender<Read>),
    Write {
        text: String,
        secret: bool,
    },
}

const GONE: &str = "the thread that speaks to it ended";
const STUCK: &str = "the program that copied still does not answer";

/// The reading thread, one read at a time.
struct Thread {
    /// `None` once this is dropped, which ends the thread.
    asks: Option<Sender<Ask>>,
    /// The answer of a read given up on, which the thread still waits for.
    late: Option<Receiver<Read>>,
    handle: Option<JoinHandle<()>>,
    patience: Duration,
}

impl Thread {
    fn start(
        connect: impl Fn() -> Result<Box<dyn Connection>, String> + Send + 'static,
        patience: Duration,
    ) -> Result<Self, String> {
        let (asks, asked) = channel();
        let handle = std::thread::Builder::new()
            .name("fanalor-clipboard".to_owned())
            .spawn(move || answer(&connect, &asked))
            .map_err(|error| format!("no thread to read it on: {error}"))?;
        Ok(Self {
            asks: Some(asks),
            late: None,
            handle: Some(handle),
            patience,
        })
    }

    /// What the thread read, or an error past the deadline — and at once
    /// while it still waits for a read given up on: no second one is asked
    /// for, and what the first may yet bring is of an older paste.
    fn read(&mut self) -> Read {
        let (reply, answered) = channel();
        self.ask(Ask::Read(reply))?;
        match answered.recv_timeout(self.patience) {
            Ok(read) => read,
            Err(RecvTimeoutError::Timeout) => {
                self.late = Some(answered);
                Err(format!(
                    "the program that copied did not answer in {:?}",
                    self.patience
                ))
            }
            Err(RecvTimeoutError::Disconnected) => Err(GONE.to_owned()),
        }
    }

    /// Has the thread write `text`, after what it was asked before. Whether
    /// that worked is not waited for: it is for a clipboard that never says.
    fn write(&mut self, text: &str, secret: bool) -> Result<(), String> {
        let text = text.to_owned();
        self.ask(Ask::Write { text, secret })
    }

    fn ask(&mut self, ask: Ask) -> Result<(), String> {
        if self.stuck() {
            return Err(STUCK.to_owned());
        }
        let asks = self.asks.as_ref().ok_or(GONE)?;
        asks.send(ask).map_err(|_| GONE.to_owned())
    }

    /// Whether the thread still waits for a read given up on.
    fn stuck(&mut self) -> bool {
        let waiting = self
            .late
            .as_ref()
            .is_some_and(|late| matches!(late.try_recv(), Err(TryRecvError::Empty)));
        if !waiting {
            self.late = None;
        }
        waiting
    }
}

impl Drop for Thread {
    /// Ends the thread and waits for it, or leaves it when it is stuck: it
    /// owns all it reads through, the Wayland display included, and ends by
    /// itself when its read does.
    fn drop(&mut self) {
        self.asks = None;
        if self.stuck() {
            return;
        }
        if let Some(handle) = self.handle.take() {
            // Its panic, if it had one, was reported when it happened.
            let _ = handle.join();
        }
    }
}

/// The reading thread: does each of `asked` until there is nobody left to
/// ask.
fn answer(connect: &impl Fn() -> Result<Box<dyn Connection>, String>, asked: &Receiver<Ask>) {
    let mut connection = connect();
    for ask in asked {
        if connection.is_err() {
            connection = connect();
        }
        let connection = connection.as_mut().map_err(|error| error.clone());
        match ask {
            // Nobody there: the read was given up on, and its text let go.
            Ask::Read(reply) => drop(reply.send(connection.and_then(|c| c.read()))),
            Ask::Write { text, secret } => {
                if let Err(error) = connection.and_then(|c| c.write(&text, secret)) {
                    log::warn!("the system's clipboard could not be written: {error}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
