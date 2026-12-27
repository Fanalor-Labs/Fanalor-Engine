use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::*;

const SOON: Duration = Duration::from_millis(50);
/// Far more than any read here may take, on a busy machine too.
const LONG: Duration = Duration::from_secs(20);

/// A clipboard whose owner answers with what the test sends it, when it
/// does; what is written goes to `written`.
struct Slow {
    answers: Receiver<Read>,
    asked: Arc<AtomicUsize>,
    written: Sender<String>,
    /// Said when this is dropped.
    _dropped: Sender<()>,
}

impl Connection for Slow {
    fn read(&mut self) -> Read {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.answers.recv().unwrap_or(Ok(None))
    }

    fn write(&mut self, text: &str, secret: bool) -> Result<(), String> {
        let secret = if secret { " (secret)" } else { "" };
        let sent = self.written.send(format!("{text}{secret}"));
        sent.map_err(|error| error.to_string())
    }
}

struct Owner {
    answers: Sender<Read>,
    asked: Arc<AtomicUsize>,
    written: Receiver<String>,
    dropped: Receiver<()>,
}

/// A slow clipboard and the program that answers for it.
fn slow(patience: Duration) -> (Thread, Owner) {
    let (answers, answered) = channel();
    let (say_dropped, dropped) = channel();
    let (write, written) = channel();
    let asked = Arc::new(AtomicUsize::new(0));
    let slow = Mutex::new(Some(Slow {
        answers: answered,
        asked: Arc::clone(&asked),
        written: write,
        _dropped: say_dropped,
    }));
    let connect = move || match slow.lock().expect("no panic").take() {
        Some(slow) => Ok(Box::new(slow) as Box<dyn Connection>),
        None => Err("connected twice".to_owned()),
    };
    let thread = Thread::start(connect, patience).expect("a thread");
    let owner = Owner {
        answers,
        asked,
        written,
        dropped,
    };
    (thread, owner)
}

fn text(read: Read) -> Option<String> {
    read.expect("an answer")
}

#[test]
fn an_owner_that_answers_is_read() {
    let (mut thread, owner) = slow(LONG);
    owner.answers.send(Ok(Some("a".to_owned()))).expect("open");
    owner.answers.send(Ok(None)).expect("open");
    owner.answers.send(Err("busy".to_owned())).expect("open");
    assert_eq!(text(thread.read()).as_deref(), Some("a"));
    assert_eq!(text(thread.read()), None);
    assert_eq!(thread.read(), Err("busy".to_owned()));
}

#[test]
fn a_hung_owner_is_given_up_on_and_not_asked_again_until_it_ends() {
    let (mut thread, owner) = slow(SOON);
    let start = Instant::now();
    assert!(thread.read().is_err());
    assert!(start.elapsed() >= SOON);

    // Stuck: answered at once, with no second read queued behind it.
    thread.patience = LONG;
    let start = Instant::now();
    for _ in 0..100 {
        assert!(thread.read().is_err());
    }
    assert!(start.elapsed() < LONG, "none of them waited");
    assert_eq!(owner.asked.load(Ordering::SeqCst), 1);

    // It answers at last: that text is of the old paste, and the next read
    // is a new one.
    owner
        .answers
        .send(Ok(Some("old".to_owned())))
        .expect("open");
    owner
        .answers
        .send(Ok(Some("new".to_owned())))
        .expect("open");
    while thread.stuck() {
        std::thread::yield_now();
    }
    assert_eq!(text(thread.read()).as_deref(), Some("new"));
    assert_eq!(owner.asked.load(Ordering::SeqCst), 2);
}

#[test]
fn dropping_it_ends_the_thread_and_its_connection() {
    let (thread, owner) = slow(LONG);
    drop(thread);
    // Joined: gone already, not only on its way.
    assert_eq!(owner.dropped.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn dropping_it_while_stuck_does_not_wait_and_the_thread_ends_by_itself() {
    let (mut thread, owner) = slow(SOON);
    assert!(thread.read().is_err());
    drop(thread);
    assert_eq!(
        owner.dropped.try_recv(),
        Err(TryRecvError::Empty),
        "still reading, on what it owns"
    );
    drop(owner.answers);
    assert_eq!(
        owner.dropped.recv_timeout(LONG),
        Err(RecvTimeoutError::Disconnected)
    );
}

#[test]
fn it_connects_again_after_a_failure_and_a_panic_is_an_error() {
    let tries = AtomicUsize::new(0);
    struct Broken;
    impl Connection for Broken {
        fn read(&mut self) -> Read {
            panic!("a clipboard crate's bug")
        }
        fn write(&mut self, _: &str, _: bool) -> Result<(), String> {
            Ok(())
        }
    }
    let connect = move || match tries.fetch_add(1, Ordering::SeqCst) {
        0 | 1 => Err("no display".to_owned()),
        _ => Ok(Box::new(Broken) as Box<dyn Connection>),
    };
    let mut thread = Thread::start(connect, LONG).expect("a thread");
    assert_eq!(thread.read(), Err("no display".to_owned()));
    for _ in 0..2 {
        let ended = thread.read().expect_err("the thread panicked");
        assert!(ended.contains("ended"), "{ended}");
    }
}

/// One connection for both ways, Wayland's: a copy goes after the read
/// before it, and is refused, not queued, behind one that hangs — a cut
/// then deletes nothing.
#[test]
fn a_write_on_the_same_connection_is_refused_while_a_read_hangs() {
    let (thread, owner) = slow(SOON);
    let mut patient = Patient {
        thread,
        writer: None,
    };
    assert_eq!(patient.write("mine", true), Ok(()));
    let written = owner.written.recv_timeout(LONG);
    assert_eq!(written.as_deref(), Ok("mine (secret)"));
    assert!(patient.read().is_err());
    assert_eq!(patient.write("lost", false), Err(STUCK.to_owned()));
    owner.answers.send(Ok(None)).expect("open");
    while patient.thread.stuck() {
        std::thread::yield_now();
    }
    assert_eq!(patient.write("again", false), Ok(()));
    assert_eq!(owner.written.recv_timeout(LONG).as_deref(), Ok("again"));
}

/// Two connections, X11's: a copy does not wait behind a hung read.
#[test]
fn a_write_goes_out_while_a_read_hangs() {
    struct Writes(Sender<String>);
    impl Connection for Writes {
        fn read(&mut self) -> Read {
            unreachable!("only written through")
        }
        fn write(&mut self, text: &str, _: bool) -> Result<(), String> {
            self.0.send(text.to_owned()).map_err(|e| e.to_string())
        }
    }
    let (thread, _owner) = slow(SOON);
    let (writes, written) = channel();
    let mut patient = Patient {
        thread,
        writer: Some(Box::new(Writes(writes))),
    };
    assert!(patient.read().is_err());
    assert_eq!(patient.write("mine", false), Ok(()));
    assert_eq!(written.try_recv().as_deref(), Ok("mine"));
}
