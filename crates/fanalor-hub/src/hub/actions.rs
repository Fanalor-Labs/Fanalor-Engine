//! What the user can do from the window: add, remove, make, open and
//! upgrade projects.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use fanalor_build::new_game::standalone;

use super::queue::{Purpose, Task, Work};
use super::versions::ENGINE_REPOSITORY;
use super::Hub;
use crate::build::{self, BuildFolders, BuildPlan};
use crate::by_hand;
use crate::engine::EngineSource;
use crate::generator::{self, NewProject};
use crate::git;
use crate::jobs::{Finished, JobEvent};
use crate::launch::Launch;
use crate::projects::{layout, now, Layout, Project};
use crate::toolchain::Toolchain;
use crate::upgrade::Upgrade;

/// `path` as an absolute path: a folder typed relative to wherever the Hub
/// was started would mean another folder the next time.
pub fn absolute(path: &Path) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|e| format!("{}: {e}", path.display()))
}

impl Hub {
    /// Adds the standalone project in `folder` and prepares its editor in
    /// the background; refused, with the reason, for a folder that is not
    /// one or is listed already.
    pub fn add_existing(&mut self, folder: &Path) -> Result<(), String> {
        self.writable()?;
        let folder = absolute(folder)?;
        let layout = layout::read(&folder).map_err(|e| e.to_string())?;
        self.list.add(Project::new(&layout.name, &folder))?;
        self.save_list();
        self.refresh();
        if self.toolchain.is_ok() {
            self.queue_build(&folder, &layout, Purpose::Prepare);
        }
        Ok(())
    }

    /// Takes the project in `folder` off the list. Its folder is left as
    /// it is: the Hub never deletes a project.
    pub fn remove(&mut self, folder: &Path) -> Result<(), String> {
        self.writable()?;
        if let Some(task) = self.unended_task(folder) {
            task.cancel_waiting();
        }
        self.list.remove(folder);
        self.left.remove(folder);
        self.save_list();
        self.refresh();
        Ok(())
    }

    /// Builds the project's editor and launches it. Already open: said so.
    /// Already building: launched once that build is done.
    pub fn open(&mut self, folder: &Path) {
        self.focus = Some(folder.to_owned());
        if let Some(editor) = self.editor(folder) {
            let pid = editor.id();
            self.tell(
                false,
                format!("{} is open already (process {pid})", folder.display()),
            );
            return;
        }
        if let Some(task) = self.unended_task(folder) {
            task.open_when_built();
            return;
        }
        match self.toolchain_and_layout(folder) {
            Ok((_, layout)) => self.queue_build(folder, &layout, Purpose::Open),
            Err(e) => self.tell(true, e),
        }
    }

    /// Makes `request`'s project, lists it, and prepares its editor in the
    /// background. Refused before anything is written: no Rust, a folder
    /// that exists, a folder inside a path engine's repository, a name the
    /// template refuses, an engine [`Hub::check_engine`] refuses.
    pub fn create(&mut self, mut request: NewProject) -> Result<(), String> {
        self.writable()?;
        let cargo = self
            .toolchain
            .as_ref()
            .map_err(ToString::to_string)?
            .cargo
            .clone();
        request.parent = absolute(&request.parent)?;
        if let EngineSource::Path(engine) = &request.engine {
            request.engine = EngineSource::Path(absolute(engine)?);
        }
        let folder = request.folder();
        if let EngineSource::Path(engine) = &request.engine {
            standalone::outside(&folder, engine)?;
        }
        if folder.exists() {
            return Err(format!("{} is there already", folder.display()));
        }
        self.generator.check_request(&request)?;
        self.check_engine(&request.engine)?;
        let folders = BuildFolders::for_project(&folder, &request.engine, &self.paths);
        let (generator, paths) = (Arc::clone(&self.generator), self.paths.clone());
        let work: Work = Box::new(move |reporter| {
            reporter.step(format!("Making {}", request.name));
            let made = generator::create(generator.as_ref(), &request, |made| {
                reporter.send(JobEvent::Created(made.to_owned()));
            })?;
            let layout = layout::read(&made).map_err(|e| e.to_string())?;
            let plan = BuildPlan::new(&made, &layout, &paths);
            build::run(reporter, &cargo, &plan).map(Finished::Editor)
        });
        let title = format!("Making {}", folder.display());
        self.push(Task::new(
            title,
            &folder,
            Purpose::Create,
            &folders.build,
            work,
        ));
        Ok(())
    }

    /// Moves the project in `folder` to engine `tag` and builds it.
    ///
    /// Refused while its editor is open (its hot reload would build the
    /// old version over the new) or a task runs or waits for it, and for a
    /// project on a path engine. A project in git with uncommitted changes
    /// is refused by the job, before anything changes. A project in no
    /// repository is upgraded only when `without_git` says the user
    /// agreed: what it changes is backed up into the project first.
    pub fn upgrade(&mut self, folder: &Path, tag: &str, without_git: bool) -> Result<(), String> {
        self.editors
            .retain_mut(crate::launch::RunningEditor::is_running);
        if let Some(editor) = self.editor(folder) {
            return Err(format!(
                "its editor is open (process {}): close it first",
                editor.id()
            ));
        }
        if self.unended_task(folder).is_some() {
            return Err(
                "a build for it is running or waiting: let it end, or cancel it".to_owned(),
            );
        }
        let (toolchain, layout) = self.toolchain_and_layout(folder)?;
        let EngineSource::Git { url, .. } = &layout.engine else {
            return Err("its engine is a path: edit the path in its Cargo.toml instead".to_owned());
        };
        if git::repository_of(folder).is_none() && !without_git {
            return Err(NOT_IN_GIT.to_owned());
        }
        let engine = EngineSource::Git {
            url: url.clone(),
            tag: tag.to_owned(),
        };
        let folders = BuildFolders::for_project(folder, &engine, &self.paths);
        let job = Upgrade {
            project: folder.to_owned(),
            tag: tag.to_owned(),
        };
        let (git, paths) = (self.git.clone(), self.paths.clone());
        let work: Work = Box::new(move |reporter| {
            job.run(reporter, &toolchain, &git, &paths)
                .map(Finished::Editor)
        });
        let title = format!("Upgrading to {tag}");
        self.push(Task::new(
            title,
            folder,
            Purpose::Upgrade,
            &folders.build,
            work,
        ));
        Ok(())
    }

    /// Stops the project's running or waiting task.
    pub fn cancel(&mut self, folder: &Path) {
        if let Some(task) = self.unended_task(folder) {
            task.cancel_waiting();
        }
    }

    /// Starts reading the engine's versions from `url` (the Hub's own
    /// repository when `None`), for the New project and Upgrade forms.
    pub fn fetch_versions(&mut self, url: Option<&str>) {
        let url = url.unwrap_or(ENGINE_REPOSITORY).to_owned();
        self.versions.fetch(&self.git, &url);
    }

    fn unended_task(&mut self, folder: &Path) -> Option<&mut Task> {
        self.tasks
            .iter_mut()
            .rev()
            .find(|t| t.project() == folder && !t.is_finished())
    }

    /// `Ok` when the list may be changed; the reason it may not.
    fn writable(&self) -> Result<(), String> {
        match self.list.read_only_reason() {
            Some(reason) => Err(format!("the project list is read-only: {reason}")),
            None => Ok(()),
        }
    }

    fn toolchain_and_layout(&self, folder: &Path) -> Result<(Toolchain, Layout), String> {
        let toolchain = self.toolchain.clone().map_err(|e| e.to_string())?;
        let layout = layout::read(folder).map_err(|e| e.to_string())?;
        Ok((toolchain, layout))
    }

    fn queue_build(&mut self, folder: &Path, layout: &Layout, purpose: Purpose) {
        let Ok(toolchain) = self.toolchain.clone() else {
            return;
        };
        let plan = BuildPlan::new(folder, layout, &self.paths);
        let title = match purpose {
            Purpose::Prepare => format!("Preparing engine {}…", layout.engine.label()),
            _ => format!("Building {}", layout.name),
        };
        let build_folder = plan.folders.build.clone();
        let asks = !self.by_hand(folder).is_empty();
        let work: Work = Box::new(move |reporter| {
            let cargo = &toolchain.cargo;
            let built = if asks {
                let ask = |_: &_| by_hand::ask_again(reporter, cargo, &plan);
                build::run_with(reporter, cargo, &plan, ask)
            } else {
                build::run(reporter, cargo, &plan)
            };
            built.map(Finished::Editor)
        });
        self.push(Task::new(title, folder, purpose, &build_folder, work));
    }

    /// Queues `task`, forgetting the project's last ended one.
    fn push(&mut self, task: Task) {
        let project = task.project().to_owned();
        self.tasks
            .retain(|t| !(t.project() == project && t.is_finished()));
        self.focus = Some(project);
        self.tasks.push(task);
        super::queue::start_ready(&mut self.tasks);
    }

    /// Lists the project a task made in `folder`.
    pub(super) fn listed(&mut self, folder: &Path) {
        let name = layout::read(folder).map_or_else(|_| folder_name(folder), |layout| layout.name);
        if let Err(e) = self.list.add(Project::new(name, folder)) {
            log::warn!("{e}");
        }
        self.save_list();
        self.refresh();
    }

    /// Launches the editor a task built for the project in `folder`.
    pub(super) fn launch(&mut self, folder: &Path, editor: &Path) {
        let Ok(toolchain) = self.toolchain.clone() else {
            return;
        };
        let launched = layout::read(folder)
            .map_err(|e| e.to_string())
            .and_then(|layout| {
                Launch {
                    editor: editor.to_owned(),
                    project: folder.to_owned(),
                    manifest: layout.manifest.clone(),
                    folders: BuildFolders::for_project(folder, &layout.engine, &self.paths),
                    log: self.paths.editor_log(folder, &layout.name),
                    cargo: toolchain.cargo,
                    extra: self.editor_args.clone(),
                }
                .start()
            });
        match launched {
            Ok(running) => {
                self.editors.push(running);
                self.list.opened(folder, now());
                self.save_list();
                self.refresh();
            }
            Err(e) => self.tell(true, e),
        }
    }

    fn save_list(&mut self) {
        if let Err(e) = self.list.save() {
            self.tell(true, format!("the project list was not saved: {e}"));
        }
    }
}

/// Why an upgrade of a project in no git repository needs the user's
/// word first.
pub const NOT_IN_GIT: &str = "it is in no git repository, so git cannot undo the upgrade: confirm, and its Cargo.toml, Cargo.lock and every file the migration changes are copied into .fanalor/upgrade-backups/ in the project first";

fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
