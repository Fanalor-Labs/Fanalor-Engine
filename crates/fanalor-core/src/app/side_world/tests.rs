//! Stage 181's acceptance: a side world drawn alone (a 3D prefab framed
//! whole, a 2D one at its colour), merged into the editor's 3D view at a
//! tint and out of its pick, never run, and let go whole when dropped.
//! Each skips without a GPU adapter unless `FANALOR_REQUIRE_GPU=1`.

mod helpers;

use std::cell::Cell;
use std::rc::Rc;

use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath};
use fanalor_ecs::World;
use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_render::render3d::{Outline3D, Overlay3D, Tonemap};
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::{
    Camera3D, Collider3D, MeshInstance3D, Name, ParticleEmitter, Projection3D, RigidBody3D,
    Sprite2D, Transform2D, Transform3D, UiButton, UiRect,
};

use self::helpers::{
    assets, courtyard, encode, loaded, named, near, opaque_share, pick, pixel_of, ready, target,
    view_draw,
};
use super::{MergedWorld3D, SideWorldSource};
use crate::app::draw::world3d::framing;
use crate::app::draw::{EditorView3D, PickRequest3D, Selection3D};
use crate::app::headless::Headless;
use crate::app::App;

const SIZE: u32 = 128;

#[test]
fn a_3d_prefab_drawn_alone_fills_its_picture_bounds_and_all() {
    let mut session = Headless::new(App::default().with_asset_root(courtyard()));
    let player = AssetPath::new("prefabs/player.prefab.ron").expect("valid");
    let side = session
        .open_side_world(&SideWorldSource::Prefab(player))
        .expect("the courtyard's player opens");
    let Some(shot) = ready(session.side_world_screenshot(side, SIZE, SIZE)) else {
        return;
    };
    let shot = shot.expect("open, so drawn");
    let share = opaque_share(&shot);
    assert!(share > 0.10, "{:.1}% of the picture drawn", share * 100.0);
    let app = session.into_app();
    let bounds = app
        .world3d
        .gathered_bounds()
        .expect("the player's meshes have bounds");
    let view_projection = framing(Some(bounds), 1.0).view_projection();
    for i in 0..8 {
        let corner = Vec3::new(
            if i & 1 == 0 {
                bounds.min.x
            } else {
                bounds.max.x
            },
            if i & 2 == 0 {
                bounds.min.y
            } else {
                bounds.max.y
            },
            if i & 4 == 0 {
                bounds.min.z
            } else {
                bounds.max.z
            },
        );
        let clip = view_projection * corner.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(
            clip.w > 0.0 && ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0,
            "corner {corner} lands at {ndc} (w {})",
            clip.w
        );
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
fn a_merged_world_is_drawn_at_its_tint_and_never_picked() {
    let mut session = Headless::new(App::default().with_asset_root(assets()));
    let unlit = AssetPath::new("materials/unlit.material.ron").expect("valid");
    let cube = |color: [f32; 4], x: f32| {
        let mut mesh = MeshInstance3D::new(MeshPath::Builtin(BuiltinMesh::Cube));
        mesh.color = color;
        mesh.material = Some(unlit.clone());
        (mesh, Transform3D::from_translation(Vec3::new(x, 0.0, 0.0)))
    };
    let world = session.world_mut();
    let camera = world.spawn();
    world.insert(
        camera,
        Camera3D {
            tonemap: Tonemap::None,
            ..Camera3D::default()
        },
    );
    let mine = world.spawn();
    let (mesh, place) = cube([0.2, 0.5, 0.9, 1.0], -1.2);
    world.insert(mine, mesh);
    world.insert(mine, place);
    let colour = [0.8, 0.6, 0.4];
    let file = loaded(&session, |side: &mut World| {
        let entity = side.spawn();
        let (mesh, place) = cube([colour[0], colour[1], colour[2], 1.0], 1.2);
        side.insert(entity, mesh);
        side.insert(entity, place);
    });
    let side = session
        .open_side_world(&SideWorldSource::Loaded(file))
        .expect("a scene read opens");
    if ready(session.screenshot(SIZE, SIZE)).is_none() {
        return;
    }
    let mut app = session.into_app();

    let placement = Affine3A::from_translation(Vec3::new(0.0, 0.0, 6.0));
    let projection = Projection3D::default();
    let side_pixel = pixel_of(&projection, placement, Vec3::new(1.2, 0.0, 0.5), SIZE);
    let mine_pixel = pixel_of(&projection, placement, Vec3::new(-1.2, 0.0, 0.5), SIZE);
    let mut asked = EditorView3D {
        placement,
        projection,
        preview: Preview3D::OFF,
        overlay: Overlay3D::NONE,
        picks: Vec::new(),
        selection: Selection3D::empty(Outline3D {
            primary: [1.0; 4],
            other: [1.0; 4],
            width: 2.0,
        }),
        inset: None,
        merged: vec![MergedWorld3D::at_strength(side, 1.0)],
    };
    let full = view_draw(&mut app, &asked, SIZE);
    asked.merged = vec![MergedWorld3D::at_strength(side, 0.5)];
    let half = view_draw(&mut app, &asked, SIZE);
    let at = |shot: &crate::Screenshot| shot.pixel(side_pixel.x as u32, side_pixel.y as u32);
    let (full, half) = (at(&full).expect("on it"), at(&half).expect("on it"));
    let rgb = |linear: [f32; 3]| {
        let [r, g, b] = encode(linear);
        [r, g, b, 255]
    };
    assert!(near(full, rgb(colour), 4), "full {full:?}");
    let halved = colour.map(|c| c * 0.5);
    assert!(near(half, rgb(halved), 4), "half {half:?} of {full:?}");

    // The pick: nothing under the side cube, the app's own under its.
    let picks = [
        PickRequest3D {
            pointer: side_pixel / SIZE as f32,
            tag: 1,
        },
        PickRequest3D {
            pointer: mine_pixel / SIZE as f32,
            tag: 2,
        },
    ];
    let answers = pick(&mut app, &asked, &picks, SIZE);
    let found = |tag: u64| {
        answers
            .iter()
            .find(|a| a.tag == tag)
            .unwrap_or_else(|| panic!("pick {tag} answered"))
            .entity
    };
    assert_eq!(found(1), None, "a side entity is never picked");
    assert_eq!(found(2), Some(mine), "the view's own still is");
}

#[test]
fn a_side_world_is_never_ticked_stepped_or_its_controls_run() {
    let calls = Rc::new(Cell::new(0_u32));
    let seen = Rc::new(Cell::new(0_usize));
    let (counted, saw) = (calls.clone(), seen.clone());
    let app = App::default()
        .with_asset_root(assets())
        .with_update(move |tick| {
            counted.set(counted.get() + 1);
            saw.set(saw.get() + named(tick.world, "Side").len());
        });
    // A screen, so the controls lay out and run.
    let mut session = Headless::new(app).with_screen(Vec2::new(320.0, 180.0));
    // The same three things in both worlds: the app's show the systems ran.
    let magenta = [1.0, 0.0, 1.0, 1.0];
    let fill = |world: &mut World, prefix: &str| {
        let emitter = world.spawn();
        world.insert(emitter, Name(format!("{prefix} emitter")));
        world.insert(emitter, Transform2D::default());
        world.insert(emitter, ParticleEmitter::default());
        let button = world.spawn();
        world.insert(button, Name(format!("{prefix} button")));
        world.insert(button, UiRect::stretched(0.0));
        world.insert(button, UiButton::default());
        world.insert(button, Sprite2D::new(magenta));
        let body = world.spawn();
        world.insert(body, Name(format!("{prefix} body")));
        world.insert(body, Transform3D::default());
        world.insert(body, Collider3D::sphere(0.5));
        let mut moving = RigidBody3D::new_dynamic(1.0);
        moving.velocity = Vec3::new(3.0, 0.0, 0.0);
        world.insert(body, moving);
    };
    fill(session.world_mut(), "Mine");
    let file = loaded(&session, |side: &mut World| fill(side, "Side"));
    let side = session
        .open_side_world(&SideWorldSource::Loaded(file))
        .expect("a scene read opens");
    session.step(30, 1.0 / 60.0);
    let app = session.into_app();
    let side = &app.side_worlds.get(side).expect("open").world;

    assert!(calls.get() > 0, "the game ticked");
    assert_eq!(seen.get(), 0, "never with a side entity");
    let alive = |world: &World, name: &str| {
        let e = named(world, name)[0];
        world.get::<ParticleEmitter>(e).expect("kept").alive()
    };
    assert!(alive(&app.world, "Mine emitter") > 0, "the app's emitted");
    assert_eq!(alive(side, "Side emitter"), 0, "no particle stepped");
    let face = |world: &World, name: &str| {
        let e = named(world, name)[0];
        world.get::<Sprite2D>(e).expect("kept").color
    };
    assert_ne!(face(&app.world, "Mine button"), magenta, "the app's ran");
    assert_eq!(face(side, "Side button"), magenta, "no control ran");
    let x = |world: &World, name: &str| {
        let e = named(world, name)[0];
        world.get::<Transform3D>(e).expect("kept").translation.x
    };
    assert!(x(&app.world, "Mine body") > 0.5, "the app's body moved");
    assert_eq!(x(side, "Side body"), 0.0, "no body stepped");
    // `Ragdoll3D` (stage 177a) is not in the tree yet: 177a adds its
    // "0 parts spawned" here.
}

#[test]
fn fifty_side_worlds_made_and_dropped_leave_the_app_as_it_was() {
    let mut session = Headless::new(App::default().with_asset_root(courtyard()));
    let kept = session.world_mut().spawn();
    session.world_mut().insert(kept, Name("Kept".into()));
    if ready(session.screenshot(16, 16)).is_none() {
        return;
    }
    let mut app = session.into_app();
    let player = SideWorldSource::Prefab(AssetPath::new("prefabs/player.prefab.ron").expect("ok"));
    let character = AssetPath::new("models/character.gltf").expect("valid");
    let entities = app.world.entity_count();
    let output = target(&app, 16);
    let mut images = None;
    for round in 0..50 {
        let side = app.open_side_world(&player).expect("opens");
        assert!(app.draw_side_world(side, &output), "round {round} drawn");
        assert!(
            app.world3d.has_model(&character),
            "round {round}: the model it names loaded"
        );
        assert!(app.drop_side_world(side), "round {round} open");
        assert!(!app.drop_side_world(side), "round {round}: once only");
        assert!(!app.draw_side_world(side, &output), "round {round}: gone");
        // Images stay loaded, as a scene change keeps them: none more
        // after the first round.
        let textures = app.textures.as_ref().map(|t| t.len());
        assert_eq!(*images.get_or_insert(textures), textures, "round {round}");
    }
    assert_eq!(app.side_worlds.len(), 0);
    assert_eq!(app.world.entity_count(), entities);
    assert!(app.world.is_alive(kept));
    assert!(!app.world3d.has_model(&character), "let go with its worlds");
    assert_eq!(app.world3d.models().map_or(0, |m| m.len()), 0);
}
