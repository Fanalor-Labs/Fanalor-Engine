//! A job's side of the channel: its steps, its programs' output, its end.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use super::{Finished, JobEvent};
use crate::process;

/// What a job's thread reports through, and runs its programs with.
#[derive(Debug)]
pub struct Reporter {
    events: Sender<JobEvent>,
    cancelled: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
}

/// The error a cancelled job ends with.
pub const CANCELLED: &str = "cancelled";

impl Reporter {
    pub(super) fn new(
        events: Sender<JobEvent>,
        cancelled: Arc<AtomicBool>,
        child: Arc<Mutex<Option<Child>>>,
    ) -> Self {
        Self {
            events,
            cancelled,
            child,
        }
    }

    /// Tells the window something. A window that has gone (the Hub
    /// closing) hears nothing, which is no error.
    pub fn send(&self, event: JobEvent) {
        let _ = self.events.send(event);
    }

    /// A new step began: `title`.
    pub fn step(&self, title: impl Into<String>) {
        let title = title.into();
        log::info!("{title}");
        self.send(JobEvent::Step(title));
    }

    /// A line of output for the window.
    pub fn line(&self, line: impl Into<String>) {
        self.send(JobEvent::Output(line.into()));
    }

    /// Whether the window asked the job to stop.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub(super) fn finish(&self, outcome: Result<Finished, String>) {
        self.send(JobEvent::Finished(outcome));
    }

    /// Runs `command` to its end: each line it writes on stderr goes to the
    /// window, each on stdout to `on_stdout`. An error when it cannot
    /// start, fails, or the job is cancelled while it runs.
    pub fn run(&self, mut command: Command, mut on_stdout: impl FnMut(&str)) -> Result<(), String> {
        if self.is_cancelled() {
            return Err(CANCELLED.to_owned());
        }
        let program = command.get_program().to_string_lossy().into_owned();
        process::own_group(&mut command);
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run {program}: {e}"))?;
        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            return Err(format!("{program} started with no output to read"));
        };
        let events = self.events.clone();
        let stderr_lines = std::thread::spawn(move || {
            for_each_line(stderr, |line| {
                let _ = events.send(JobEvent::Output(line.to_owned()));
            });
        });
        self.hold(child)?;
        for_each_line(stdout, &mut on_stdout);
        let _ = stderr_lines.join();
        let child = self.child.lock().map(|mut child| child.take());
        let Ok(Some(mut child)) = child else {
            // `Job::cancel` took it, killed it and waited for it.
            return Err(CANCELLED.to_owned());
        };
        let status = child
            .wait()
            .map_err(|e| format!("cannot wait for {program}: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{program} failed ({status})"))
        }
    }

    /// Keeps `child` where `Job::cancel` can reach it; stopped at once
    /// when the job was cancelled before or while it was put there. The
    /// flag is read again under the lock: a cancel that came between a
    /// first look and the lock found nothing to stop.
    fn hold(&self, mut child: Child) -> Result<(), String> {
        let Ok(mut held) = self.child.lock() else {
            process::stop(&mut child, process::STOP_GRACE);
            return Err("a job's lock was poisoned".to_owned());
        };
        if self.is_cancelled() {
            drop(held);
            process::stop(&mut child, process::STOP_GRACE);
            return Err(CANCELLED.to_owned());
        }
        *held = Some(child);
        Ok(())
    }
}

/// Each line `from` writes, as text, until it ends: bytes that are not
/// UTF-8 replaced, the line ending dropped.
fn for_each_line(from: impl Read, mut each: impl FnMut(&str)) {
    let mut reader = BufReader::new(from);
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        match reader.read_until(b'\n', &mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buffer);
                each(line.trim_end_matches(['\n', '\r']));
            }
        }
    }
}
