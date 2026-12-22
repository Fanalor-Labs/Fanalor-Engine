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
use fanalor_core::game::library::GameLibrary;
use fanalor_core::game::watch::SourceWatcher;
use fanalor_core::UiFrame;

use super::project::NamedGame;
use super::source::{locate, GameSource};
use super::target::built_library;
use crate::editor::Editor;

mod failure;
pub(crate) use failure::Failure;

/// How many compiler errors the Game menu shows.
const SHOWN_ERRORS: usize = 6;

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

    /// A library — rebuilt, or loaded again from the Game menu — the
    /// scene would not read with: `problem` says why.
    pub(super) fn not_loaded(&mut self, problem: String) {
        self.failure = Some(Failure::not_loaded(problem));
    }

    /// A library held for a network session that does not end: `details`
    /// says what it waits for. Cleared when it is swapped in ([`took`]).
    ///
    /// [`took`]: Self::took
    pub(super) fn waiting(&mut self, details: String) {
        self.failure = Some(Failure::waiting(details));
    }

    /// A game was swapped in — rebuilt, or loaded again from the Game
    /// menu: what the last build failed at is no longer the case.
    pub(crate) fn took(&mut self) {
        self.failure = None;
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
                self.failure = Some(Failure::build_failed(format!("could not start cargo: {e}")));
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
                        self.failure = Some(Failure::not_loaded(problem));
                        None
                    }
                }
            }
            BuildOutcome::Failed(output) => {
                let errors = summary(&output, SHOWN_ERRORS);
                log::error!("the game did not build; the old code keeps running:\n{errors}");
                self.failure = Some(Failure::build_failed(errors));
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
                    editor.game.reload.not_loaded(problem);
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
}
