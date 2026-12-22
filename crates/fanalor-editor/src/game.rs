//! The project's game, loaded from its library and run by Play.
//!
//! The editor links no game code; it loads the game crate's `cdylib`
//! ([`fanalor_core::game::library`]) — the one `build.ron` names, or the one
//! `--game` points at — registers its components, and reads the scene back
//! in so the components the scene held as unknowns become the game's own
//! types. Play makes a fresh game from the library and the loop runs its
//! turns; Stop drops it with the rest of the play session.
//!
//! A game named by a manifest is also watched ([`reload`]): a change to
//! its sources rebuilds it, and the new library replaces the old one —
//! mid-play too — with the world carried across through the registries.
//!
//! Unloading is the same in reverse: the scene is written out through the
//! game's registry and read back through the engine's, and the registries
//! are reset.
//!
//! **A library the editor loaded is never unloaded while it runs.** One
//! that is replaced, unloaded or fails to install is retired: dropped
//! without [`GameLibrary::close`], which keeps it mapped until the process
//! ends ([`fanalor_core::game::library`]). Its code may still be reached
//! from places no swap can find them all in — a side world drawn around a
//! prefab, a network play client's world, a scene read in flight on a
//! worker, a replication server's component names — and unloading under
//! any of them is a crash (#246). The cost is the copy each was loaded
//! from, kept beside the library until the editor exits (`retired.rs`).
//! `close` is `unsafe` and this crate forbids `unsafe`, so the rule cannot
//! be broken by accident.

use std::path::PathBuf;

use fanalor_core::game::library::GameLibrary;
use fanalor_core::{Game, UiFrame};
use fanalor_scene::ComponentRegistry;

use crate::editor::Editor;
use crate::play::PlayState;
use crate::selection::Selection;

mod project;
pub(crate) mod reload;
mod retired;
mod source;
mod target;

use fanalor_core::game::swap::rebuild;

/// The asset root the build manifest at `manifest` names.
pub(crate) fn project_assets(manifest: &std::path::Path) -> Result<PathBuf, String> {
    project::assets_of(manifest)
}

/// The loaded game, or why there is none, and how it is rebuilt.
#[derive(Default)]
pub(crate) struct GameHost {
    library: Option<GameLibrary>,
    /// The size of the copy `library` was loaded from, as its file was
    /// when it was installed.
    library_bytes: u64,
    /// The libraries done with, kept loaded.
    pub(crate) retired: retired::Retired,
    /// A library to swap in once network play's session has ended.
    waiting: Option<Waiting>,
    /// Asked for with `--game`; otherwise the project's is looked up.
    asked: Option<PathBuf>,
    /// Why the last load did not happen, for the menu to say.
    problem: Option<String>,
    /// Whether the first frame's load has been tried.
    tried: bool,
    /// Watching the game's sources and rebuilding them, when the game was
    /// named by a manifest.
    pub(crate) reload: reload::Reload,
}

impl GameHost {
    /// A host that loads the library at `path` instead of the project's, or
    /// the one the build manifest at `path` names.
    pub(crate) fn at(path: PathBuf) -> Self {
        Self {
            asked: Some(path),
            ..Self::default()
        }
    }

    /// The loaded library's path.
    pub(crate) fn loaded(&self) -> Option<&std::path::Path> {
        self.library.as_ref().map(GameLibrary::path)
    }

    /// Why no game is loaded, when one was looked for and not found.
    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// A fresh game for a play session, if one is loaded.
    pub(crate) fn new_game(&self) -> Option<Box<dyn Game>> {
        self.library.as_ref().map(GameLibrary::new_game)
    }

    /// The game to load: the one asked for — a library named directly, or
    /// the game a build manifest names — or the project's.
    fn wanted(&self) -> Result<Option<Wanted>, String> {
        let named = match &self.asked {
            Some(path) if path.extension().is_some_and(|ext| ext == "ron") => {
                project::named_by(path)?
                    .ok_or_else(|| format!("{} names no game crate", path.display()))?
            }
            Some(path) => {
                return Ok(Some(Wanted {
                    library: path.clone(),
                    named: None,
                }))
            }
            None => match project::named(&fanalor_assets::default_root())? {
                Some(named) => named,
                None => return Ok(None),
            },
        };
        Ok(Some(Wanted {
            library: named.library.clone(),
            named: Some(named),
        }))
    }
}

/// A library held back while network play's session ends ([`install`]).
struct Waiting {
    library: GameLibrary,
    /// Its copy's size, as at [`install`].
    bytes: u64,
    /// The clients of the session ended for it, to start again.
    clients: Option<usize>,
}

/// A library to load, and the crate it comes from when that is known.
struct Wanted {
    library: PathBuf,
    named: Option<project::NamedGame>,
}

/// Loads the game once, on the first frame, before a scene the command
/// line asked for is read: its components must be named by then.
///
/// A library that will not load — built apart from this editor, so its
/// stamp differs (a `cargo build --workspace`, whose tools turn on other
/// engine features), or not built yet — is built with this editor once,
/// as a change to its sources would be (d109), when its sources are
/// known, and loaded when that is done: the editor does not stay without
/// its game.
pub(crate) fn load_at_start(editor: &mut Editor, frame: &mut UiFrame<'_>) {
    if std::mem::replace(&mut editor.game.tried, true) {
        return;
    }
    load(editor, frame);
    if editor.game.library.is_none() && editor.game.reload.can_build() {
        if let Some(problem) = editor.game.problem() {
            log::info!("{problem}: building the game with this editor, once, then loading it");
            editor.game.reload.rebuild();
        }
    }
}

/// Loads the project's game, replacing one already loaded — mid-play too —
/// and watches its sources when it knows them.
pub(crate) fn load(editor: &mut Editor, frame: &mut UiFrame<'_>) {
    let wanted = match editor.game.wanted() {
        Ok(Some(wanted)) => wanted,
        Ok(None) => {
            editor.game.problem = None;
            return;
        }
        Err(problem) => {
            log::warn!("no game loaded: {problem}");
            editor.game.problem = Some(problem);
            return;
        }
    };
    if let Some(named) = &wanted.named {
        editor.game.reload.watch(named);
    }
    open_and_install(editor, frame, &wanted.library);
}

/// Opens the library at `path` and puts it in place of the loaded one, or
/// says why not and keeps the one there is.
pub(crate) fn open_and_install(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    path: &std::path::Path,
) -> bool {
    let library = match GameLibrary::open(path) {
        Ok(library) => library,
        Err(error) => {
            log::warn!("no game loaded: {error}");
            editor.game.problem = Some(error.to_string());
            return false;
        }
    };
    install(editor, frame, library)
}

/// Puts `library` in place of the loaded game's ([`swap_in`]), or, while
/// network play runs, ends its session and holds `library` until the
/// session is gone ([`finish_waiting`]): the old game hears each peer
/// leave and takes its player away while it still knows whose is whose —
/// `NetOwner` is not part of a scene, so the swap would drop it and leave
/// every player orphaned beside the ones the new session makes. `true`
/// when it is held.
fn install(editor: &mut Editor, frame: &mut UiFrame<'_>, library: GameLibrary) -> bool {
    // Its copy is the file as it was a moment ago, when it was opened.
    let bytes = std::fs::metadata(library.path()).map_or(0, |m| m.len());
    if !editor.netplay.is_running() && editor.game.waiting.is_none() {
        return swap_in(editor, frame, library, bytes);
    }
    let ended = crate::netplay::end(editor, frame);
    let mut clients = ended;
    if let Some(earlier) = editor.game.waiting.take() {
        clients = clients.or(earlier.clients);
        editor.game.retired.retire(earlier.library, earlier.bytes);
    }
    if ended.is_some() {
        log::info!("network play: ending the session to swap the rebuilt game in");
    }
    editor.game.waiting = Some(Waiting {
        library,
        bytes,
        clients,
    });
    true
}

/// Once a frame: swaps in the library [`install`] held, once network
/// play's session is gone, and starts the session again if Play still
/// runs — with the old game, when the new one would not read the scene.
pub(crate) fn finish_waiting(editor: &mut Editor, frame: &mut UiFrame<'_>) {
    if frame.net.is_active() {
        return;
    }
    let Some(waiting) = editor.game.waiting.take() else {
        return;
    };
    if !swap_in(editor, frame, waiting.library, waiting.bytes) {
        let problem = editor.game.problem.clone().unwrap_or_default();
        editor.game.reload.not_loaded(problem);
    }
    if let Some(clients) = waiting.clients {
        if editor.play.state() != PlayState::Editing {
            crate::netplay::begin_again(editor, frame, clients);
        }
    }
}

/// Puts `library` in place of the loaded game's, the world read across
/// from one's components to the other's, and retires the old one. A play
/// session goes on with a fresh game from the new library. `false`, with
/// the old game still in place and running, when the scene does not read
/// with the new one's components.
fn swap_in(editor: &mut Editor, frame: &mut UiFrame<'_>, library: GameLibrary, bytes: u64) -> bool {
    let mut registry = ComponentRegistry::with_defaults();
    library.register(&mut registry);
    let playing = editor.play.state() != PlayState::Editing;
    // The old game's turns end before its types are written out — within
    // the play session, so what its game set of the UI (its HUD size)
    // stays for the next.
    if playing {
        frame.reload_game(None);
    }
    if !swap_registry(editor, frame, registry) {
        let problem = format!(
            "{} was not loaded: the scene does not read with its components (see the log)",
            library.path().display()
        );
        editor.game.problem = Some(problem);
        if playing {
            frame.reload_game(editor.game.new_game());
        }
        editor.game.retired.retire(library, bytes);
        return false;
    }
    *frame.registry = ComponentRegistry::with_defaults();
    library.register(frame.registry);
    // The prefab store reads instances through the new components from
    // now on, not from its next use.
    frame.prefabs.use_registry(frame.registry);
    if playing {
        frame.reload_game(Some(library.new_game()));
    }
    editor.game.problem = None;
    editor.game.reload.took();
    let old_bytes = std::mem::replace(&mut editor.game.library_bytes, bytes);
    if let Some(old) = editor.game.library.replace(library) {
        editor.game.retired.retire(old, old_bytes);
    }
    true
}

/// Unloads the game, if one is loaded, leaving its components in the scene
/// as unknown components the next load reads back.
pub(crate) fn unload(editor: &mut Editor, frame: &mut UiFrame<'_>) {
    if editor.game.library.is_none() {
        return;
    }
    editor.stop_play(frame);
    frame.set_game(None);
    editor.game.reload.stop();
    swap_registry(editor, frame, ComponentRegistry::with_defaults());
    *frame.registry = ComponentRegistry::with_defaults();
    frame.prefabs.use_registry(frame.registry);
    if let Some(library) = editor.game.library.take() {
        let bytes = std::mem::take(&mut editor.game.library_bytes);
        editor.game.retired.retire(library, bytes);
    }
    if let Some(waiting) = editor.game.waiting.take() {
        editor.game.retired.retire(waiting.library, waiting.bytes);
    }
}

/// Reads the scene back in through `registry` and makes it the editor's,
/// keeping the selection. `false`, with the scene as it was, when the scene
/// does not read through it.
fn swap_registry(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    registry: ComponentRegistry,
) -> bool {
    let selected = editor.selection.ids(frame.world);
    // Both hold entities the rebuild is about to replace.
    editor.gizmo.cancel_drag();
    editor.shape.cancel_drag();
    let result = rebuild(frame.world, &editor.registry, &registry);
    frame.reset_physics();
    frame.resolve_scene_assets();
    editor.selection = Selection::from_ids(frame.world, &selected);
    match result {
        Ok(()) => {
            editor.registry = registry;
            true
        }
        Err(error) => {
            log::error!("could not read the scene through the game's components: {error}");
            false
        }
    }
}
