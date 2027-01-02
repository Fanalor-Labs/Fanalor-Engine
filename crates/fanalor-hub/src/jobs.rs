//! Work the Hub does in the background — a build, an upgrade, a new
//! project — on a thread of its own, reporting to the window as it goes.
//!
//! The window polls each job once a frame ([`Job::poll`]) and draws its
//! [`JobState`]; the job's thread never touches the window. A job runs its
//! programs through its [`Reporter`], which streams their output and lets
//! the window cancel them.

mod reporter;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

pub use reporter::Reporter;

use crate::process;

/// Lines of output a job keeps for the window; older ones are dropped.
pub const KEPT_LINES: usize = 2_000;

/// What a job tells the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobEvent {
    /// A new step began.
    Step(String),
    /// A line a program wrote.
    Output(String),
    /// Crates done of the total.
    Progress {
        /// Done.
        done: usize,
        /// Of.
        total: usize,
    },
    /// A compiler error, as a terminal shows it.
    Error(String),
    /// A project was made in this folder (before it is built).
    Created(PathBuf),
    /// The job ended.
    Finished(Result<Finished, String>),
}

/// What a job that succeeded made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finished {
    /// The editor's binary, built by this job.
    Editor(PathBuf),
}

/// A job as the window shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobState {
    /// The step it is on, or the last one.
    pub step: String,
    /// Crates done.
    pub done: usize,
    /// Of this many.
    pub total: usize,
    /// The compiler's errors.
    pub errors: Vec<String>,
    /// The last [`KEPT_LINES`] lines its programs wrote.
    pub output: Vec<String>,
    /// How it ended, once it has.
    pub outcome: Option<Result<Finished, String>>,
}

impl JobState {
    /// What its `cargo xtask migrate` could not do and asks for by hand
    /// (`by hand: <file>: <why>` lines): an upgrade that builds is not done
    /// with while there is one, and its build's output buries it.
    pub fn by_hand(&self) -> impl Iterator<Item = &str> {
        self.output
            .iter()
            .filter_map(|line| line.strip_prefix("by hand: "))
    }
}

/// A job running, or ended.
#[derive(Debug)]
pub struct Job {
    title: String,
    project: PathBuf,
    events: Receiver<JobEvent>,
    cancelled: Arc<AtomicBool>,
    child: Arc<Mutex<Option<std::process::Child>>>,
    state: JobState,
}

impl Job {
    /// Starts `work` on a thread of its own, for the project at `project`.
    /// What `work` answers is the job's outcome; a panic in it is one too.
    pub fn spawn(
        title: impl Into<String>,
        project: &Path,
        work: impl FnOnce(&Reporter) -> Result<Finished, String> + Send + 'static,
    ) -> Self {
        let (sender, events) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let child = Arc::new(Mutex::new(None));
        let reporter = Reporter::new(sender, Arc::clone(&cancelled), Arc::clone(&child));
        let title = title.into();
        let name = format!("hub job: {title}");
        let spawned = std::thread::Builder::new().name(name).spawn(move || {
            let outcome =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&reporter)))
                    .unwrap_or_else(|_| {
                        Err("the job stopped on an internal error (see the log)".into())
                    });
            reporter.finish(outcome);
        });
        let mut job = Self {
            title,
            project: project.to_owned(),
            events,
            cancelled,
            child,
            state: JobState::default(),
        };
        if let Err(e) = spawned {
            job.state.outcome = Some(Err(format!("cannot start a thread: {e}")));
        }
        job
    }

    /// What it is doing, as the window titles it.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The project it is for.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// Its state, as of the last [`poll`](Self::poll).
    pub fn state(&self) -> &JobState {
        &self.state
    }

    /// Whether it has ended.
    pub fn is_finished(&self) -> bool {
        self.state.outcome.is_some()
    }

    /// Takes in what the job said since the last call; the events, for a
    /// caller acting on one (a project created, an editor built).
    pub fn poll(&mut self) -> Vec<JobEvent> {
        let mut taken = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(event) => {
                    self.apply(&event);
                    taken.push(event);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.state.outcome.is_none() {
                        let lost = Err("the job ended without a word".to_owned());
                        self.state.outcome = Some(lost.clone());
                        taken.push(JobEvent::Finished(lost));
                    }
                    break;
                }
            }
        }
        taken
    }

    fn apply(&mut self, event: &JobEvent) {
        let state = &mut self.state;
        match event {
            JobEvent::Step(step) => state.step.clone_from(step),
            JobEvent::Output(line) => {
                state.output.push(line.clone());
                if state.output.len() > KEPT_LINES {
                    let over = state.output.len() - KEPT_LINES;
                    state.output.drain(..over);
                }
            }
            JobEvent::Progress { done, total } => (state.done, state.total) = (*done, *total),
            JobEvent::Error(error) => state.errors.push(error.clone()),
            JobEvent::Created(_) => {}
            JobEvent::Finished(outcome) => state.outcome = Some(outcome.clone()),
        }
    }

    /// Stops it: the program it is running, and everything that program
    /// started, is stopped ([`process::stop`]) on a thread of its own, and
    /// the job starts no other. The thread's handle, for a caller that
    /// must see it done (the Hub closing); `None` when nothing ran.
    pub fn cancel(&self) -> Option<std::thread::JoinHandle<()>> {
        self.cancelled.store(true, Ordering::SeqCst);
        let child = self.child.lock().map(|mut child| child.take());
        let Ok(Some(mut child)) = child else {
            return None;
        };
        let title = self.title.clone();
        let stopper = std::thread::Builder::new()
            .name(format!("hub stop: {title}"))
            .spawn(move || process::stop(&mut child, process::STOP_GRACE));
        match stopper {
            Ok(handle) => Some(handle),
            Err(e) => {
                log::warn!("cannot stop {title} on a thread ({e})");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
