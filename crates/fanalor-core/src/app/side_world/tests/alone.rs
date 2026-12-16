//! A side world drawn alone: a 3D prefab or model framed whole, a 2D one
//! at its colour, fitted however large or small it is.

use fanalor_assets::AssetPath;
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, Transform2D};

use super::helpers::{assets, corners, courtyard, edge_clear, loaded, near, opaque_share, ready};
use super::SIZE;
use crate::app::headless::Headless;
use crate::app::side_world::SideWorldSource;
use crate::app::App;

#[test]
fn a_3d_prefab_or_model_drawn_alone_fills_its_picture_bounds_and_all() {
    for path in ["prefabs/player.prefab.ron", "models/character.gltf"] {
        let mut session = Headless::new(App::default().with_asset_root(courtyard()));
        let source = SideWorldSource::Prefab(AssetPath::new(path).expect("valid"));
        let side = session
            .open_side_world(&source)
            .unwrap_or_else(|e| panic!("the courtyard's {path} opens: {e}"));
        let Some(shot) = ready(session.side_world_screenshot(side, SIZE, SIZE)) else {
            return;
        };
        let shot = shot.expect("open, so drawn");
        // Drawn on, and nowhere near all of it: the frame leaves room
        // around, cleared transparent to the edge.
        let share = opaque_share(&shot);
        assert!(
            (0.10..0.6).contains(&share),
            "{path}: {:.1}% of the picture drawn",
            share * 100.0
        );
        assert!(edge_clear(&shot), "{path}: drawn to the picture's edge");
        assert_eq!(shot.pixel(0, 0).map(|p| p[3]), Some(0), "{path}: corner");
        // Every corner of what it drew lands inside the view it was drawn
        // through.
        let app = session.into_app();
        let framed = &app.side_worlds.get(side).expect("open").framed;
        let bounds = framed.gathered_bounds().expect("its meshes have bounds");
        let view_projection = framed.drawn().expect("drawn").view_projection();
        for corner in corners(bounds) {
            let clip = view_projection * corner.extend(1.0);
            let ndc = clip.truncate() / clip.w;
            assert!(
                clip.w > 0.0 && ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0 && ndc.z <= 1.0,
                "{path}: corner {corner} lands at {ndc} (w {})",
                clip.w
            );
        }
    }
}

#[test]
fn a_2d_prefab_drawn_alone_shows_its_sprite_at_its_colour() {
    let mut session = Headless::new(App::default().with_asset_root(assets()));
    let coin = AssetPath::new("prefabs/coin.ron").expect("valid");
    let side = session
        .open_side_world(&SideWorldSource::Prefab(coin))
        .expect("the platformer's coin opens");
    let Some(shot) = ready(session.side_world_screenshot(side, SIZE, SIZE)) else {
        return;
    };
    let shot = shot.expect("open, so drawn");
    // Frame 0 of the sheet, its middle texel: what the middle of a
    // picture fitted to the coin shows.
    let sheet = image::open(assets().join("sprites/coin.png"))
        .expect("the coin's sheet decodes")
        .to_rgba8();
    let texel = sheet.get_pixel(8, 8).0;
    let middle = shot.pixel(SIZE / 2, SIZE / 2).expect("on the picture");
    assert!(
        near(middle, texel, 4),
        "the coin's middle {middle:?}, its texel {texel:?}"
    );
    // Transparent around it, not the scene's background.
    assert_eq!(shot.pixel(0, 0).map(|p| p[3]), Some(0));
}

#[test]
fn a_2d_world_however_large_or_small_is_fitted_whole() {
    // A thousand units across, and a hundredth of one: past the zoom a
    // person may use either way.
    for size in [1000.0_f32, 0.01] {
        let mut session = Headless::new(App::default().with_asset_root(assets()));
        let file = loaded(&session, |world: &mut World| {
            let square = world.spawn();
            world.insert(square, Sprite2D::new([0.2, 0.6, 0.3, 1.0]));
            world.insert(
                square,
                Transform2D::from_translation(Vec2::new(3.0, -2.0) * size)
                    .with_scale(Vec2::splat(size)),
            );
        });
        let side = session
            .open_side_world(&SideWorldSource::Loaded(file))
            .expect("a scene read opens");
        let Some(shot) = ready(session.side_world_screenshot(side, SIZE, SIZE)) else {
            return;
        };
        let shot = shot.expect("open, so drawn");
        // A square fitted to a square picture with a twentieth of room
        // around: 1 / 1.05² of it.
        let share = opaque_share(&shot);
        assert!(
            (0.85..0.95).contains(&share),
            "{size} units: {:.1}% of the picture drawn",
            share * 100.0
        );
        assert!(edge_clear(&shot), "{size} units: drawn to the edge");
        let middle = shot.pixel(SIZE / 2, SIZE / 2).expect("on the picture");
        assert_eq!(middle[3], 255, "{size} units: the middle {middle:?}");
    }
}
