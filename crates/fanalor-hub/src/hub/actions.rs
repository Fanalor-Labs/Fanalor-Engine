//! What the user can do from the window: add, remove, make, open and
//! upgrade projects.

use std::path::Path;
use std::sync::Arc;

use super::queue::{Purpose, Task, Work};
use super::Hub;
use crate::build::{self, BuildFolders, BuildPlan};
use crate::generator::{self, NewProject};
use crate::jobs::{Finished, JobEvent};
use crate::launch::Launch;
use crate::projects::{layout, now, Layout, Project};
use crate::toolchain::Toolchain;
use crate::upgrade::{self, Upgrade};

impl Hub {
    /// Adds the standalone project in `folder` and prepares its editor in
    /// the background; refused, with the reason, for a folder that is not
    /// one or is listed already.
    pub fn add_existing(&mut self, folder: &Path) -> Result<(), String> {
        let layout = layout::read(folder).map_err(|e| e.to_string())?;
        self.list.add(Project::new(&layout.name, folder))?;
        self.save_list();
        self.refresh();
        if self.toolchain.is_ok() {
            self.queue_build(folder, &layout, Purpose::Prepare);
        }
        Ok(())
    }

    /// Takes the project in `folder` off the list. Its folder is left as
    /// it is: the Hub never deletes a project.
    pub fn remove(&mut self, folder: &Path) {
        if let Some(task) = self
            .tasks
            .iter_mut()
            .rev()
            .find(|t| t.project() == folder && !t.is_finished())
        {
            task.cancel_waiting();
        }
        self.list.remove(folder);
        self.save_list();
        self.refresh();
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
        if let Some(task) = self
            .tasks
            .iter_mut()
            .rev()
            .find(|t| t.project() == folder && !t.is_finished())
        {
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
    /// that exists, a name the template refuses.
    pub fn create(&mut self, request: NewProject) -> Result<(), String> {
        let cargo = self
            .toolchain
            .as_ref()
            .map_err(ToString::to_string)?
            .cargo
            .clone();
        let folder = request.folder();
        if folder.exists() {
            return Err(format!("{} is there already", folder.display()));
        }
        self.generator
            .check_name(&request.name, request.dimension)?;
        let folders = BuildFolders::for_project(&folder, &request.engine, &self.paths);
        let (generator, paths) = (Arc::clone(&self.generator), self.paths.clone());
        let work: Work = Box::new(move |reporter| {
            reporter.step(format!("Making {}", request.name));
            let made = generator::create(generator.as_ref(), &request)?;
            reporter.send(JobEvent::Created(made.clone()));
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
    /// Refused at once on uncommitted changes, so it can always be undone.
    pub fn upgrade(&mut self, folder: &Path, tag: &str) -> Result<(), String> {
        let (toolchain, layout) = self.toolchain_and_layout(folder)?;
        if layout.engine.tag().is_none() {
            return Err("its engine is a path: edit the path in its Cargo.toml instead".to_owned());
        }
        upgrade::check(&self.git, folder).map_err(|e| e.to_string())?;
        let mut engine = layout.engine.clone();
        if let crate::engine::EngineSource::Git { tag: at, .. } = &mut engine {
            tag.clone_into(at);
        }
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
        if let Some(task) = self
            .tasks
            .iter_mut()
            .rev()
            .find(|t| t.project() == folder && !t.is_finished())
        {
            task.cancel_waiting();
        }
    }

    /// Starts reading the engine's versions from `url` (the Hub's own
    /// repository when `None`), for the New project and Upgrade forms.
    pub fn fetch_versions(&mut self, url: Option<&str>) {
        let url = url.unwrap_or(super::versions::ENGINE_REPOSITORY).to_owned();
        self.versions.fetch(&self.git, &url);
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
        let work: Work = Box::new(move |reporter| {
            build::run(reporter, &toolchain.cargo, &plan).map(Finished::Editor)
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
        let launched = layout::read(folder)
            .map_err(|e| e.to_string())
            .and_then(|layout| {
                Launch {
                    editor: editor.to_owned(),
                    project: folder.to_owned(),
                    manifest: layout.manifest.clone(),
                    folders: BuildFolders::for_project(folder, &layout.engine, &self.paths),
                    log: self.paths.editor_log(&layout.name),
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

fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
