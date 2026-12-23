//! The editor's start: its command line read, the window, the game and
//! the bridge set up, and the loop run.
//!
//! `cargo run -p fanalor-editor [scene.ron] [--bridge [port]] [--game
//! library-or-build.ron]`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::editor::Editor;
use fanalor_assets::AssetPath;
use fanalor_core::{App, WindowConfig};
use fanalor_render::glam::Vec2;
use fanalor_scene::{SceneId, Sprite2D, Transform2D};

/// The sample texture this repository ships, under the asset root.
const CHECKER: &str = "sprites/checker.png";

/// Runs the editor on this process's command line until its window
/// closes: `[scene.ron] [--bridge [port]] [--game library-or-build.ron]`.
pub fn main() {
    // The engine's logger, not a bare `env_logger`: it copies every line
    // into the ring the Console window and the bridge read.
    fanalor_core::logging::init(false);

    let Some(args) = Args::parse(std::env::args().skip(1)) else {
        log::error!(
            "usage: fanalor-editor [scene.ron] [--bridge [port]] [--game library-or-build.ron]"
        );
        std::process::exit(2);
    };

    let mut app = App::new(WindowConfig::new(crate::document::EDITOR));

    let mut editor = Editor::default();
    let mut asset_root = None;
    // A game's own manifest brings its own assets: its scenes, its input
    // map, its sprites are under the folder it names.
    if let Some(manifest) = args
        .game
        .as_ref()
        .filter(|p| p.extension().is_some_and(|e| e == "ron"))
    {
        match crate::game::project_assets(manifest) {
            Ok(root) => {
                asset_root = Some(root.clone());
                app = app.with_asset_root(root);
            }
            Err(problem) => log::error!("{problem}"),
        }
    }
    let for_a_game = args.game.is_some();
    // A library named on the command line; otherwise the project's, from
    // `build.ron`, loaded on the first frame either way.
    if let Some(path) = args.game {
        editor.game = crate::game::GameHost::at(path);
    }
    let asset_root = asset_root.unwrap_or_else(fanalor_assets::default_root);
    match args.scene {
        // Opened on the first frame: opening needs the frame's stores.
        Some(scene) => editor.dialogs.open_at_start(scene),
        // Something to look at on the first run, before anything has been
        // opened. It names the checker this repository ships, so the texture
        // path — and hot reload over it — is visible without opening a scene.
        None if shows_demo(&asset_root, for_a_game) => spawn_demo_scene(&mut app),
        // A game's own project: the engine's checkers are not its scene
        // (its assets may hold the checker, as `new-game` copies it, and
        // a 3D game would be greeted by three 2D sprites). An empty scene
        // in its own view.
        None => editor.dialogs.start_empty(),
    }
    // `--bridge [port]`: let `fanalor-mcp` drive this editor, on this
    // machine only. Off unless asked for.
    if let Some(port) = args.bridge {
        match fanalor_bridge::BridgeServer::start(port) {
            Ok(server) => editor.bridge = Some(server),
            Err(e) => log::error!("could not start the editor bridge on port {port}: {e}"),
        }
    }
    // Shared with the hook each loss of the GPU device runs.
    let editor = Rc::new(RefCell::new(editor));
    let recovering = crate::recovery::on_every_loss(Rc::clone(&editor), asset_root);
    app.with_ui(move |ui, frame| editor.borrow_mut().ui(ui, frame))
        // The unsaved scene, written to a recovery file (`recovery.rs`).
        .with_every_device_loss(recovering)
        .with_hot_reload()
        // The close button asks "save changes?" when there are some.
        .with_close_guard()
        // No `with_simulation`: the editor starts in `Editing`, which is the
        // correct default for an authoring tool, and the toolbar's Play is what
        // turns the switch on.
        .run();
}

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
struct Args {
    /// A scene to open, as an asset path.
    scene: Option<AssetPath>,
    /// The port `--bridge` asks for — its argument, or the default. 0 lets
    /// the system pick a free one, which the bridge logs as it starts.
    bridge: Option<u16>,
    /// The game `--game` names — a library, or a build manifest naming its
    /// crate — instead of the project's.
    game: Option<std::path::PathBuf>,
}

impl Args {
    /// `None` for something it does not understand: an unknown flag, a
    /// second scene, a scene that is not a scene path.
    fn parse(args: impl Iterator<Item = String>) -> Option<Self> {
        let mut parsed = Self::default();
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            if arg == "--bridge" {
                let port = args
                    .next_if(|next| next.parse::<u16>().is_ok())
                    .and_then(|port| port.parse().ok());
                parsed.bridge = Some(port.unwrap_or(fanalor_bridge::DEFAULT_PORT));
            } else if arg == "--game" {
                parsed.game = Some(args.next()?.into());
            } else if arg.starts_with("--") || parsed.scene.is_some() {
                return None;
            } else {
                match crate::scene_file::scene_path(&arg) {
                    Ok(path) => parsed.scene = Some(path),
                    Err(e) => {
                        log::error!("{e}");
                        return None;
                    }
                }
            }
        }
        Some(parsed)
    }
}

/// Whether the editor starts on the demo scene over `asset_root`: only
/// where the checker it names is, and never for a game (`--game`).
fn shows_demo(asset_root: &std::path::Path, for_a_game: bool) -> bool {
    !for_a_game && asset_root.join(CHECKER).is_file()
}

fn spawn_demo_scene(app: &mut App) {
    let palette = [
        ([1.0, 0.35, 0.35, 1.0], Vec2::new(-0.6, 0.0), 0.0),
        ([0.35, 1.0, 0.45, 1.0], Vec2::new(0.0, 0.0), 0.4),
        ([0.4, 0.55, 1.0, 1.0], Vec2::new(0.6, 0.0), 0.8),
    ];

    for (color, position, rotation) in palette {
        let entity = app.world.spawn();
        app.world.insert(entity, SceneId::new());
        app.world.insert(
            entity,
            Transform2D::from_translation(position)
                .with_scale(Vec2::splat(0.4))
                .with_rotation(rotation),
        );
        let mut sprite = Sprite2D::new(color);
        // Only the path. The handle is `None` until `resumed` resolves it,
        // because there is no device to upload with until a window exists.
        sprite.texture = Some(AssetPath::new(CHECKER).expect("a valid asset path"));
        app.world.insert(entity, sprite);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Option<Args> {
        Args::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_scene_and_the_bridge_come_in_either_order() {
        let both = parse("scenes/a.ron --bridge 47900").expect("parses");
        assert_eq!(
            both.scene.as_ref().map(AssetPath::as_str),
            Some("scenes/a.ron")
        );
        assert_eq!(both.bridge, Some(47900));
        let flag_first = parse("--bridge scenes/a.ron").expect("parses");
        assert_eq!(flag_first.bridge, Some(fanalor_bridge::DEFAULT_PORT));
        assert!(flag_first.scene.is_some());
        // A free port, picked by the system: what the editor's tests use.
        let any = parse("--bridge 0").expect("parses");
        assert_eq!(any.bridge, Some(0));
        assert_eq!(parse(""), Some(Args::default()));
        assert_eq!(parse("--nope"), None);
        assert_eq!(parse("a.ron b.ron"), None);
        assert_eq!(parse("a.png"), None);
        let game = parse("--game target/debug/libgame.so scenes/a.ron").expect("parses");
        assert_eq!(game.game, Some("target/debug/libgame.so".into()));
        assert!(game.scene.is_some());
        assert_eq!(parse("--game"), None, "the flag needs its path");
    }

    #[test]
    fn the_demo_is_shown_only_where_its_checker_is() {
        let engine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        assert!(shows_demo(&engine, false), "this repository's assets");
        let game = fanalor_testkit::Scratch::new("fanalor-editor-demo-test");
        assert!(
            !shows_demo(&game, false),
            "no checker: an empty scene instead"
        );
    }

    #[test]
    fn a_game_shows_no_demo_even_with_the_checker() {
        // `new-game` copies the engine's sprites, the checker among them;
        // `main` passes whether `--game` was given (the bridge suite
        // `place3d` pins that wiring).
        let project = fanalor_testkit::Scratch::new("fanalor-editor-demo-game");
        let engine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        std::fs::create_dir_all(project.join("sprites")).expect("sprites");
        std::fs::copy(engine.join(CHECKER), project.join(CHECKER)).expect("the checker");
        assert!(shows_demo(&project, false), "no game: the demo");
        assert!(!shows_demo(&project, true), "a game: an empty scene");
    }
}
