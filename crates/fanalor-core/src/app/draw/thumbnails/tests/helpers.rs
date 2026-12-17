//! What the thumbnails' tests share: a project on disk, a headless app
//! on it, and a frame of thumbnails asked for and updated.

use std::path::{Path, PathBuf};

use fanalor_assets::AssetPath;
use fanalor_ecs::World;
use fanalor_scene::format::save;
use fanalor_scene::{ComponentRegistry, SceneId, Sprite2D, Transform2D};

use crate::app::headless::{Headless, ScreenshotError};
use crate::app::ui_views::RecordedViews;
use crate::app::App;
use crate::ui::TextureId;

/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

/// A project's assets folder under `dir`, made.
pub fn assets(dir: &Path) -> PathBuf {
    let assets = dir.join("assets");
    std::fs::create_dir_all(&assets).expect("the assets folder");
    assets
}

/// `world` saved as the scene file `path` under `assets`, every entity
/// with no id given one.
pub fn write_scene(assets: &Path, path: &str, mut world: World) -> AssetPath {
    let entities: Vec<_> = world.entities().collect();
    for entity in entities {
        if world.get::<SceneId>(entity).is_none() {
            world.insert(entity, SceneId::new());
        }
    }
    let to = assets.join(path);
    std::fs::create_dir_all(to.parent().expect("a folder")).expect("folders");
    save(&world, &ComponentRegistry::with_defaults(), &to).expect("saved");
    AssetPath::new(path).expect("valid")
}

/// A prefab of one 2D sprite of `color`, written as `path`.
pub fn sprite_prefab(assets: &Path, path: &str, color: [f32; 4]) -> AssetPath {
    let mut world = World::new();
    let entity = world.spawn();
    world.insert(entity, Sprite2D::new(color));
    world.insert(entity, Transform2D::default());
    write_scene(assets, path, world)
}

/// A headless app on `assets` with its device made, or `None` — said —
/// where there is no adapter and none is required.
pub fn session(assets: &Path) -> Option<Headless> {
    let mut session = Headless::new(App::default().with_asset_root(assets));
    match session.screenshot(8, 8) {
        Ok(_) => Some(session),
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            None
        }
        Err(e) => panic!("the device: {e}"),
    }
}

/// One frame: `paths` asked for, as a layout asks, then the update
/// before the next layout. Answers the ids the asks gave.
pub fn frame(
    session: &mut Headless,
    views: &mut RecordedViews,
    paths: &[AssetPath],
) -> Vec<Option<TextureId>> {
    let ids = paths
        .iter()
        .map(|path| session.app_mut().asset_thumbnails.ask(path))
        .collect();
    session.app_mut().update_asset_thumbnails(views);
    ids
}
