//! The Hub's state: the list as the window shows it, the jobs running for
//! its projects, the editors it started, and what the user is told.
//!
//! The window ([`crate::ui`]) reads this and calls its actions
//! ([`actions`]); [`Hub::poll`], once a frame, takes in what the jobs did
//! and acts on it — a project made is listed, an editor built is launched.

mod actions;
mod new_engines;
mod poller;
mod queue;
mod versions;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use actions::{absolute, NOT_IN_GIT};
pub use new_engines::{release, NewEngines};
pub use poller::keep_polling;
pub use queue::{Purpose, Task};
pub use versions::{own_tag, released_tag, Versions, ENGINE_REPOSITORY};

use crate::generator::{EngineTemplate, Generator};
use crate::git::GIT;
use crate::jobs::JobEvent;
use crate::launch::RunningEditor;
use crate::paths::HubPaths;
use crate::projects::{layout, Layout, LayoutError, ListError, Project, ProjectList};
use crate::toolchain::{Missing, Toolchain};

/// One project as the list shows it.
#[derive(Debug, Clone)]
pub struct Row {
    /// The list's entry.
    pub project: Project,
    /// What its folder says it is; `Err` for a folder that is gone or not
    /// a project any more.
    pub layout: Result<Layout, LayoutError>,
}

impl Row {
    fn read(project: &Project) -> Self {
        Self {
            project: project.clone(),
            layout: layout::read(&project.folder),
        }
    }

    /// Whether its folder is gone.
    pub fn is_missing(&self) -> bool {
        matches!(self.layout, Err(LayoutError::NotAFolder(_)))
    }
}

/// Something to tell the user, at the top of the window until closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Whether it is a problem, drawn as a warning.
    pub problem: bool,
    /// What to say.
    pub text: String,
}

/// The Hub.
pub struct Hub {
    paths: HubPaths,
    list: ProjectList,
    rows: Vec<Row>,
    toolchain: Result<Toolchain, Missing>,
    git: PathBuf,
    generator: Arc<dyn Generator>,
    tasks: Vec<Task>,
    editors: Vec<RunningEditor>,
    versions: Versions,
    notice: Option<Notice>,
    /// What each project's upgrade left to change by hand ([`by_hand`]).
    ///
    /// [`by_hand`]: crate::by_hand
    left: HashMap<PathBuf, Vec<String>>,
    /// The project whose job the window's job panel shows.
    pub focus: Option<PathBuf>,
    /// Arguments every editor it launches is given after `--game`.
    pub editor_args: Vec<String>,
}

impl Hub {
    /// The Hub over the files in `paths`, finding the toolchain on this
    /// machine and making projects from the engine's template.
    pub fn new(paths: HubPaths) -> Self {
        Self::with(paths, Toolchain::find(), Arc::new(EngineTemplate))
    }

    /// The Hub with a toolchain and a generator given: a test's.
    pub fn with(
        paths: HubPaths,
        toolchain: Result<Toolchain, Missing>,
        generator: Arc<dyn Generator>,
    ) -> Self {
        let mut notice = None;
        let list = match ProjectList::load(paths.projects_file()) {
            Ok(list) => list,
            Err(e) => {
                log::error!("{e}");
                // A list moved aside starts again empty; one that is a
                // newer Hub's, or could not be read, is never written.
                let list = match &e {
                    ListError::Malformed { .. } => ProjectList::empty(paths.projects_file()),
                    _ => ProjectList::read_only(paths.projects_file(), e.to_string()),
                };
                let text = match &e {
                    ListError::Malformed { .. } => e.to_string(),
                    _ => format!("{e}. Nothing this Hub does is saved to it."),
                };
                notice = Some(Notice {
                    problem: true,
                    text,
                });
                list
            }
        };
        let mut hub = Self {
            paths,
            list,
            rows: Vec::new(),
            toolchain,
            git: PathBuf::from(GIT),
            generator,
            tasks: Vec::new(),
            editors: Vec::new(),
            versions: Versions::default(),
            notice,
            left: HashMap::new(),
            focus: None,
            editor_args: Vec::new(),
        };
        hub.refresh();
        hub
    }

    /// The Hub's files.
    pub fn paths(&self) -> &HubPaths {
        &self.paths
    }

    /// The list, as last read.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The toolchain, or what to install.
    pub fn toolchain(&self) -> &Result<Toolchain, Missing> {
        &self.toolchain
    }

    /// The generator new projects are made with.
    pub fn generator(&self) -> &dyn Generator {
        self.generator.as_ref()
    }

    /// The engine versions on offer.
    pub fn versions(&self) -> &Versions {
        &self.versions
    }

    /// Why the list is not saved, when it is not: a newer Hub's file, or
    /// one that could not be read.
    pub fn read_only(&self) -> Option<&str> {
        self.list.read_only_reason()
    }

    /// What the user is being told.
    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    /// Closes the notice.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
    }

    /// Tells the user `text`, at the top of the window; a `problem` is
    /// drawn as one and logged as a warning.
    pub fn tell(&mut self, problem: bool, text: impl Into<String>) {
        let text = text.into();
        if problem {
            log::warn!("{text}");
        } else {
            log::info!("{text}");
        }
        self.notice = Some(Notice { problem, text });
    }

    /// Reads every project's folder again.
    pub fn refresh(&mut self) {
        self.rows = self.list.projects().iter().map(Row::read).collect();
    }

    /// The task for the project at `folder`: running, waiting, or the
    /// last one ended.
    pub fn task(&self, folder: &Path) -> Option<&Task> {
        self.tasks.iter().rev().find(|t| t.project() == folder)
    }

    /// The task the job panel shows: the focused project's.
    pub fn focused_task(&self) -> Option<&Task> {
        self.focus.as_deref().and_then(|folder| self.task(folder))
    }

    /// What is left to change by hand in the project at `folder` since its
    /// upgrade, `<file>: <why>` each, as of its last build.
    pub fn by_hand(&self, folder: &Path) -> &[String] {
        self.left.get(folder).map_or(&[], Vec::as_slice)
    }

    /// The editor this Hub started for the project at `folder`, while it
    /// is open.
    pub fn editor(&self, folder: &Path) -> Option<&RunningEditor> {
        self.editors.iter().find(|e| e.project() == folder)
    }

    /// Stops the jobs still running and everything their programs started,
    /// and waits for that (a few seconds at most). The editors it started
    /// stay open. Dropping the Hub does it too.
    pub fn stop_jobs(&mut self) {
        let stopping: Vec<_> = self.tasks.iter().filter_map(Task::cancel).collect();
        for stopper in stopping {
            let _ = stopper.join();
        }
    }

    /// Takes in what the jobs did, starts the tasks that were waiting, and
    /// forgets the editors that closed. On a clock of its own
    /// ([`keep_polling`]) and once a frame.
    pub fn poll(&mut self) {
        let mut events = Vec::new();
        for task in &mut self.tasks {
            let (project, purpose, opens) =
                (task.project().to_owned(), task.purpose(), task.opens());
            for event in task.poll() {
                events.push((project.clone(), purpose, opens, event));
            }
        }
        for (project, purpose, opens, event) in events {
            self.on_event(&project, purpose, opens, event);
        }
        queue::start_ready(&mut self.tasks);
        queue::prune(&mut self.tasks);
        self.editors.retain_mut(RunningEditor::is_running);
        self.versions.poll();
    }

    /// Acts on what the task for `project` said: `opens` is whether that
    /// task — not a later one for the project — launches its editor.
    fn on_event(&mut self, project: &Path, purpose: Purpose, opens: bool, event: JobEvent) {
        match event {
            JobEvent::Created(folder) => self.listed(&folder),
            JobEvent::ByHand(left) if left.is_empty() => {
                self.left.remove(project);
            }
            JobEvent::ByHand(left) => {
                self.left.insert(project.to_owned(), left);
            }
            JobEvent::Finished(Ok(crate::jobs::Finished::Editor(editor))) => {
                self.refresh();
                if purpose == Purpose::Open || opens {
                    self.launch(project, &editor);
                }
            }
            JobEvent::Finished(Err(_)) => self.refresh(),
            _ => {}
        }
    }
}

impl Drop for Hub {
    /// Stops the jobs still running, and everything their programs
    /// started, and waits for that (a few seconds at most): a build the
    /// window no longer shows is work nobody waits for. The editors it
    /// started stay open.
    fn drop(&mut self) {
        self.stop_jobs();
    }
}
