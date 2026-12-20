//! The Hub's tasks: a job for a project, started once no other job is
//! building in the same folder.
//!
//! Cargo locks a build folder for one build at a time, and the record of
//! who built what in a shared folder ([`crate::build::owners`]) is read
//! and written around a build; so the Hub runs one task per build folder
//! at a time, and the others wait, shown as waiting.

use std::path::{Path, PathBuf};

use crate::jobs::{Finished, Job, JobEvent, JobState, Reporter};

/// The work of a task, run on its job's thread.
pub type Work = Box<dyn FnOnce(&Reporter) -> Result<Finished, String> + Send>;

/// Why a task runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// To build a project's editor ahead of an Open.
    Prepare,
    /// To build and launch it.
    Open,
    /// To move it to another engine version.
    Upgrade,
    /// To make a new project and prepare it.
    Create,
}

enum State {
    Waiting(Work),
    Running(Job),
    Cancelled,
}

/// A task for one project.
pub struct Task {
    title: String,
    project: PathBuf,
    purpose: Purpose,
    folder: PathBuf,
    opens: bool,
    state: State,
}

impl Task {
    /// A task waiting to run `work` for `project`, building in `folder`.
    pub fn new(
        title: impl Into<String>,
        project: &Path,
        purpose: Purpose,
        folder: &Path,
        work: Work,
    ) -> Self {
        Self {
            title: title.into(),
            project: project.to_owned(),
            purpose,
            folder: folder.to_owned(),
            opens: purpose == Purpose::Open,
            state: State::Waiting(work),
        }
    }

    /// What it does.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The project.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// Why it runs.
    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// Whether its editor is launched once built: an Open, or a task the
    /// user asked to open while it ran.
    pub fn opens(&self) -> bool {
        self.opens
    }

    /// Asks for its editor to be launched once it is built.
    pub fn open_when_built(&mut self) {
        self.opens = true;
    }

    /// Whether it waits for another task's build folder.
    pub fn is_waiting(&self) -> bool {
        matches!(self.state, State::Waiting(_))
    }

    /// Whether it has ended: done, failed or cancelled.
    pub fn is_finished(&self) -> bool {
        match &self.state {
            State::Waiting(_) => false,
            State::Running(job) => job.is_finished(),
            State::Cancelled => true,
        }
    }

    /// Its job's state, once it runs.
    pub fn state(&self) -> Option<&JobState> {
        match &self.state {
            State::Running(job) => Some(job.state()),
            _ => None,
        }
    }

    pub(super) fn poll(&mut self) -> Vec<JobEvent> {
        match &mut self.state {
            State::Running(job) => job.poll(),
            _ => Vec::new(),
        }
    }

    /// Stops it if it runs; the handle of the thread stopping its
    /// program, if one runs ([`Job::cancel`]).
    pub fn cancel(&self) -> Option<std::thread::JoinHandle<()>> {
        match &self.state {
            State::Running(job) => job.cancel(),
            _ => None,
        }
    }

    /// Stops it and, if it was waiting, takes it off the queue.
    pub(super) fn cancel_waiting(&mut self) {
        if self.is_waiting() {
            self.state = State::Cancelled;
        } else {
            let _ = self.cancel();
        }
    }

    fn start(&mut self) {
        let state = std::mem::replace(&mut self.state, State::Cancelled);
        self.state = match state {
            State::Waiting(work) => State::Running(Job::spawn(&self.title, &self.project, work)),
            other => other,
        };
    }

    fn is_running(&self) -> bool {
        matches!(&self.state, State::Running(job) if !job.is_finished())
    }
}

/// Starts each waiting task whose build folder no running task uses, in
/// the order they were asked for.
pub(super) fn start_ready(tasks: &mut [Task]) {
    for i in 0..tasks.len() {
        if !tasks[i].is_waiting() {
            continue;
        }
        let busy = tasks
            .iter()
            .any(|other| other.is_running() && other.folder == tasks[i].folder);
        if !busy {
            tasks[i].start();
        }
    }
}

/// Forgets every ended task but each project's last: the one the window
/// shows.
pub(super) fn prune(tasks: &mut Vec<Task>) {
    let mut keep = vec![true; tasks.len()];
    for (i, task) in tasks.iter().enumerate() {
        let later = tasks[i + 1..].iter().any(|t| t.project == task.project);
        keep[i] = !(task.is_finished() && later);
    }
    let mut keep = keep.into_iter();
    tasks.retain(|_| keep.next().unwrap_or(true));
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn finishes(answer: u8) -> Work {
        Box::new(move |_| {
            std::thread::sleep(Duration::from_millis(50));
            Ok(Finished::Editor(PathBuf::from(answer.to_string())))
        })
    }

    #[test]
    fn two_tasks_on_1_folder_run_one_after_the_other_and_another_folder_at_once() {
        let folder = Path::new("/build/v0.6.0");
        let mut tasks = vec![
            Task::new("a", Path::new("/a"), Purpose::Prepare, folder, finishes(1)),
            Task::new("b", Path::new("/b"), Purpose::Prepare, folder, finishes(2)),
            Task::new(
                "c",
                Path::new("/c"),
                Purpose::Prepare,
                Path::new("/c/target"),
                finishes(3),
            ),
        ];
        start_ready(&mut tasks);
        let waiting: Vec<bool> = tasks.iter().map(Task::is_waiting).collect();
        assert_eq!(waiting, [false, true, false]);

        let start = Instant::now();
        while !tasks.iter().all(Task::is_finished) {
            assert!(start.elapsed() < Duration::from_secs(10), "stuck");
            for task in &mut tasks {
                task.poll();
            }
            start_ready(&mut tasks);
            std::thread::sleep(Duration::from_millis(5));
        }
        let outcomes: Vec<_> = tasks
            .iter()
            .map(|t| t.state().and_then(|s| s.outcome.clone()))
            .collect();
        assert_eq!(
            outcomes,
            [1, 2, 3].map(|n| Some(Ok(Finished::Editor(PathBuf::from(n.to_string())))))
        );
    }

    #[test]
    fn pruning_keeps_1_ended_task_per_project_and_every_unended_one() {
        let folder = Path::new("/f");
        let ended = |project: &str| {
            let mut task = Task::new(
                "t",
                Path::new(project),
                Purpose::Prepare,
                folder,
                finishes(1),
            );
            task.cancel_waiting();
            task
        };
        let mut tasks = vec![
            ended("/a"),
            ended("/a"),
            ended("/b"),
            Task::new("w", Path::new("/a"), Purpose::Open, folder, finishes(2)),
        ];
        prune(&mut tasks);
        let left: Vec<(&Path, bool)> = tasks
            .iter()
            .map(|t| (t.project(), t.is_finished()))
            .collect();
        assert_eq!(left, [(Path::new("/b"), true), (Path::new("/a"), false)]);
    }

    #[test]
    fn a_waiting_task_cancelled_never_runs_and_an_open_opens_1_editor() {
        let mut task = Task::new(
            "a",
            Path::new("/a"),
            Purpose::Prepare,
            Path::new("/f"),
            finishes(1),
        );
        assert!(!task.opens());
        task.open_when_built();
        assert!(task.opens());
        task.cancel_waiting();
        assert!(task.is_finished());
        assert!(task.state().is_none());
        let open = Task::new(
            "o",
            Path::new("/a"),
            Purpose::Open,
            Path::new("/f"),
            finishes(1),
        );
        assert!(open.opens());
    }
}
