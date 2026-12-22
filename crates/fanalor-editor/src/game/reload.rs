//! Rebuilding the game when its sources change, and swapping it in.
//!
//! A change to the crate's sources queues a build; the build runs off the
//! frame while the old code keeps running; a library that built replaces
//! the loaded one mid-play ([`super::install`]); one that did not build, or
//! that will not load, leaves the old code running and says why — in a
//! line over the scene and in full in the Game menu. A change made during
//! a build queues one more, so the last edit is always the one built.

use std::path::{Path, PathBuf};

use fanalor_core::game::builder::{summary, BuildOutcome, GameBuild};
use fanalor_core::game::library::{GameLibrary, LoadError};
use fanalor_core::game::stamp::Mismatch;
use fanalor_core::game::watch::SourceWatcher;
use fanalor_core::UiFrame;

use super::project::NamedGame;
use super::source::{locate, GameSource};
use super::target::built_library;
use crate::editor::Editor;

/// How many compiler errors the Game menu shows.
const SHOWN_ERRORS: usize = 6;

/// What a build that failed says, over the scene and in the Game menu.
const BUILD_FAILED: &str = "Build failed: the old code runs";

/// What a build whose library was not swapped in says.
const NOT_LOADED: &str = "The rebuilt game was not loaded";

/// The watch on a game's sources and the build it last started.
#[derive(Default)]
pub(crate) struct Reload {
    /// The game being watched, and how it builds.
    source: Option<(NamedGame, GameSource)>,
    watcher: Option<SourceWatcher>,
    build: Option<GameBuild>,
    /// A build is wanted: something changed since the last one started.
    queued: bool,
    /// Why the last build did not replace the running game.
    failure: Option<Failure>,
}

/// Why the last build did not replace the running game: one line to show
/// where the person looks, and the whole reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    /// What happened, and what to do about it when one thing will do.
    pub(crate) headline: &'static str,
    /// The whole of it: cargo's errors, or why the library was refused.
    pub(crate) details: String,
}

impl Failure {
    fn new(headline: &'static str, details: String) -> Self {
        Self { headline, details }
    }

    /// A library the build made that would not load.
    ///
    /// Built with the editor's own packages, the library has the editor's
    /// features; when its engine types still differ from this editor's,
    /// the engine's or the editor's sources changed since this editor was
    /// built, and only a new editor loads it.
    fn refused(error: &LoadError) -> Self {
        let stale_editor = matches!(
            error,
            LoadError::Refused {
                mismatch: Mismatch::Types,
                ..
            }
        );
        let headline = if stale_editor {
            "The game was built from newer engine code than this editor: \
             close the editor and open it again"
        } else {
            NOT_LOADED
        };
        Self::new(headline, error.to_string())
    }
}

impl Reload {
    /// Watches `named`'s sources, unless they are watched already.
    pub(crate) fn watch(&mut self, named: &NamedGame) {
        if self.source.as_ref().is_some_and(|(n, _)| n == named) {
            return;
        }
        *self = Self::default();
        let source = match locate(&named.project, &named.package) {
            Ok(source) => source,
            Err(problem) => {
                log::warn!("the game will not be rebuilt on a change: {problem}");
                return;
            }
        };
        match SourceWatcher::new(&source.dir) {
            Ok(watcher) => self.watcher = Some(watcher),
            Err(problem) => log::warn!("the game will not be rebuilt on a change: {problem}"),
        }
        self.source = Some((named.clone(), source));
    }

    /// Stops watching, and stops a build under way.
    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Whether there are sources to rebuild from.
    pub(crate) fn can_build(&self) -> bool {
        self.source.is_some()
    }

    pub(crate) fn building(&self) -> bool {
        self.build.is_some()
    }

    /// Whether a build runs or is asked for: the game may yet change.
    pub(crate) fn pending(&self) -> bool {
        self.build.is_some() || self.queued
    }

    /// Why the last build did not replace the running game, while it is
    /// the last.
    pub(crate) fn failure(&self) -> Option<&Failure> {
        self.failure.as_ref()
    }

    /// Asks for a build now, as a change to the sources would.
    pub(crate) fn rebuild(&mut self) {
        self.queued = true;
    }

    /// Starts the build asked for, if there is no build running.
    fn start_queued(&mut self) {
        if self.build.is_some() || !self.queued {
            return;
        }
        let Some((named, source)) = &self.source else {
            return;
        };
        self.queued = false;
        log::info!(
            "rebuilding {}: cargo {}",
            named.package,
            source.build.join(" ")
        );
        match GameBuild::start(&source.workspace, &source.build) {
            Ok(build) => self.build = Some(build),
            Err(e) => {
                self.failure = Some(Failure::new(
                    BUILD_FAILED,
                    format!("could not start cargo: {e}"),
                ));
            }
        }
    }

    /// The library a finished build produced, once the build is over and
    /// it built; `None` while it runs, or when it failed — said in
    /// [`failure`](Self::failure). A build that made its library anywhere
    /// but beside this editor, where it is loaded from, failed too: loading
    /// would bring back the old one.
    fn finished(&mut self) -> Option<PathBuf> {
        let build = self.build.as_mut()?;
        let outcome = build.poll()?;
        let messages = build.stdout();
        self.build = None;
        match outcome {
            BuildOutcome::Built => {
                let (named, _) = self.source.as_ref()?;
                match checked(&messages, named) {
                    Ok(library) => {
                        self.failure = None;
                        Some(library)
                    }
                    Err(problem) => {
                        log::error!("{problem}; the old code keeps running");
                        self.failure = Some(Failure::new(NOT_LOADED, problem));
                        None
                    }
                }
            }
            BuildOutcome::Failed(output) => {
                let errors = summary(&output, SHOWN_ERRORS);
                log::error!("the game did not build; the old code keeps running:\n{errors}");
                self.failure = Some(Failure::new(BUILD_FAILED, errors));
                None
            }
        }
    }
}

/// The library cargo's `messages` say it made for `named`, if it is the
/// one beside this editor that `named` loads.
fn checked(messages: &str, named: &NamedGame) -> Result<PathBuf, String> {
    let file = named
        .library
        .file_name()
        .ok_or_else(|| format!("{} names no file", named.library.display()))?;
    let built = built_library(messages, &named.package, file).ok_or_else(|| {
        format!(
            "the build of {} named no library {}",
            named.package,
            file.to_string_lossy()
        )
    })?;
    let same = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if same(&built) != same(&named.library) {
        return Err(format!(
            "the build wrote {}, not {} beside this editor, which it loads",
            built.display(),
            named.library.display()
        ));
    }
    Ok(named.library.clone())
}

/// Once a frame: notices changed sources, starts the build they ask for,
/// and swaps in what a finished build made — or says why it was not.
pub(crate) fn poll(editor: &mut Editor, frame: &mut UiFrame<'_>) {
    let reload = &mut editor.game.reload;
    if reload.watcher.as_mut().is_some_and(SourceWatcher::changed) {
        reload.queued = true;
    }
    if let Some(library) = reload.finished() {
        log::info!("the game was rebuilt; swapping it in");
        match GameLibrary::open(&library) {
            Ok(library) => {
                if !super::install(editor, frame, library) {
                    let problem = editor.game.problem.clone().unwrap_or_default();
                    editor.game.reload.failure = Some(Failure::new(NOT_LOADED, problem));
                }
            }
            Err(error) => {
                log::warn!("the rebuilt game was not loaded: {error}");
                editor.game.reload.failure = Some(Failure::refused(&error));
                editor.game.problem = Some(error.to_string());
            }
        }
    }
    editor.game.reload.start_queued();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(library: &str) -> NamedGame {
        NamedGame {
            package: "my-game".to_owned(),
            project: PathBuf::from("/g/game"),
            library: PathBuf::from(library),
        }
    }

    #[test]
    fn a_library_built_anywhere_but_beside_the_editor_is_refused() {
        let message = |path: &str| {
            format!(
                r#"{{"reason":"compiler-artifact","target":{{"name":"my_game"}},"filenames":["{path}"]}}"#
            )
        };
        let beside = "/t/debug/libmy_game.so";
        assert_eq!(
            checked(&message(beside), &named(beside)),
            Ok(PathBuf::from(beside))
        );
        let refused = checked(&message("/g/target/debug/libmy_game.so"), &named(beside))
            .expect_err("built elsewhere");
        assert!(
            refused.contains("/g/target/debug/libmy_game.so"),
            "{refused}"
        );
        assert!(refused.contains(beside), "{refused}");
        assert!(checked("", &named(beside)).is_err(), "no library named");
    }

    #[test]
    fn a_rebuilt_library_of_other_engine_types_asks_for_a_new_editor() {
        let path = PathBuf::from("/t/debug/libmy_game.so");
        let stale = Failure::refused(&LoadError::Refused {
            path: path.clone(),
            mismatch: Mismatch::Types,
        });
        assert!(
            stale
                .headline
                .contains("close the editor and open it again"),
            "{stale:?}"
        );
        assert!(stale.details.contains("libmy_game.so"), "{stale:?}");
        // Anything else is said as it is: a new editor would not help.
        let missing = Failure::refused(&LoadError::Missing(path));
        assert!(
            !missing.headline.contains("close the editor"),
            "{missing:?}"
        );
    }
}
