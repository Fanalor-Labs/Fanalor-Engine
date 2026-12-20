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
    /// The `cargo` the Hub built it with: its hot reload and its MCP
    /// tools run the same one, though it may be on no `PATH` the editor
    /// inherits (`~/.cargo/bin`, found by the Hub alone).
    pub cargo: PathBuf,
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

    /// The variables it is started with: the build folders, `CARGO`, and
    /// `PATH` with `cargo`'s folder first; `path` is the Hub's own `PATH`.
    pub fn env(&self, path: Option<&std::ffi::OsStr>) -> Vec<(String, std::ffi::OsString)> {
        let mut env: Vec<(String, std::ffi::OsString)> = self
            .folders
            .env()
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.as_os_str().to_owned()))
            .collect();
        env.push(("CARGO".to_owned(), self.cargo.clone().into_os_string()));
        let mut folders: Vec<PathBuf> = self
            .cargo
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .into_iter()
            .collect();
        folders.extend(path.map(std::env::split_paths).into_iter().flatten());
        match std::env::join_paths(folders) {
            Ok(joined) => env.push(("PATH".to_owned(), joined)),
            Err(e) => log::warn!("the editor keeps the Hub's PATH: {e}"),
        }
        env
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
            .envs(self.env(std::env::var_os("PATH").as_deref()))
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_too);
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
            cargo: PathBuf::from("/home/me/.cargo/bin/cargo"),
            extra: vec!["--bridge".to_owned(), "7798".to_owned()],
        };
        assert_eq!(
            launch.args(),
            ["--game", "/p/game/build.ron", "--bridge", "7798"]
        );
    }

    #[test]
    fn the_editor_gets_the_hubs_cargo_first_on_its_path_and_in_4_variables() {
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
            cargo: PathBuf::from("/home/me/.cargo/bin/cargo"),
            extra: Vec::new(),
        };
        let hubs = std::env::join_paths(["/usr/bin", "/bin"]).expect("a PATH");
        let env = launch.env(Some(&hubs));
        let keys: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            ["CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR", "CARGO", "PATH"]
        );
        assert_eq!(env[2].1, "/home/me/.cargo/bin/cargo");
        let path: Vec<PathBuf> = std::env::split_paths(&env[3].1).collect();
        assert_eq!(
            path,
            ["/home/me/.cargo/bin", "/usr/bin", "/bin"].map(PathBuf::from)
        );
    }
}
