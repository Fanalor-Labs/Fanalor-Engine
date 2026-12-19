//! Starting a project's editor, detached: it outlives the Hub, writes its
//! log to a file, and opens the project's game.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};

use crate::build::BuildFolders;
use crate::process::command;

/// An editor the Hub started.
#[derive(Debug)]
pub struct RunningEditor {
    project: PathBuf,
    child: Child,
}

impl RunningEditor {
    /// The project it opened.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// Its process id.
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Whether it is still open. Asked each frame, which also reaps it
    /// once it has closed.
    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

/// What to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The editor's binary, as this build made it.
    pub editor: PathBuf,
    /// The project's root, the editor's working folder.
    pub project: PathBuf,
    /// `game/build.ron`, passed as `--game`.
    pub manifest: PathBuf,
    /// The folders its hot reload rebuilds the game in: the ones it was
    /// built in, or the stamp would refuse the result.
    pub folders: BuildFolders,
    /// Where its log goes.
    pub log: PathBuf,
    /// More arguments, after `--game`: `--bridge 7798` for a tool driving
    /// it.
    pub extra: Vec<String>,
}

impl Launch {
    /// The editor's arguments.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec![
            "--game".to_owned(),
            self.manifest.to_string_lossy().into_owned(),
        ];
        args.extend(self.extra.iter().cloned());
        args
    }

    /// Starts it, detached from the Hub: in a process group of its own on
    /// Unix (closing the Hub's terminal does not close it), with no console
    /// on Windows. Its stdout and stderr go to [`Launch::log`].
    pub fn start(&self) -> Result<RunningEditor, String> {
        if let Some(folder) = self.log.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
        }
        let log = File::create(&self.log)
            .map_err(|e| format!("cannot create {}: {e}", self.log.display()))?;
        let log_too = log
            .try_clone()
            .map_err(|e| format!("cannot share {}: {e}", self.log.display()))?;
        let mut editor = command(&self.editor);
        editor
            .args(self.args())
            .current_dir(&self.project)
            .envs(self.folders.env())
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_too);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            editor.process_group(0);
        }
        let child = editor
            .spawn()
            .map_err(|e| format!("cannot start {}: {e}", self.editor.display()))?;
        log::info!(
            "started {} (pid {}), its log in {}",
            self.editor.display(),
            child.id(),
            self.log.display()
        );
        Ok(RunningEditor {
            project: self.project.clone(),
            child,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_opens_the_game_with_2_arguments_and_then_the_extra() {
        let launch = Launch {
            editor: PathBuf::from("/p/target/debug/my-game-editor"),
            project: PathBuf::from("/p"),
            manifest: PathBuf::from("/p/game/build.ron"),
            folders: BuildFolders {
                target: PathBuf::from("/p/target"),
                build: PathBuf::from("/hub/build/v0.6.0"),
                shared: true,
            },
            log: PathBuf::from("/hub/logs/p.log"),
            extra: vec!["--bridge".to_owned(), "7798".to_owned()],
        };
        assert_eq!(
            launch.args(),
            ["--game", "/p/game/build.ron", "--bridge", "7798"]
        );
    }
}
