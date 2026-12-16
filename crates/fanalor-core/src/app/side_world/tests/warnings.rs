//! What is said about a side world's entities: once, frame after frame,
//! however many draws a frame makes, and never taken for the app's
//! entity that shares its index. The log is the whole process's, other
//! tests' lines among it: read each frame, and tried again when they
//! crowded some out of its ring unread.

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{Outline3D, Overlay3D};
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::{Camera3D, CameraTarget, Name, Projection3D, Transform3D};

use super::helpers::{
    assets, frame_textures, loaded, named, ready, said, target, unlit_cube, view_draw,
};
use super::SIZE;
use crate::app::draw::{EditorView3D, Selection3D};
use crate::app::headless::Headless;
use crate::app::side_world::{MergedWorld3D, SideWorldId, SideWorldSource};
use crate::app::App;
use crate::logging::LogLine;

/// Fills `world` with `before` named entities, then a cube named
/// "Broken"; the cube. Each test's `before` its own, so its broken
/// entity's index is one no other test's has: the log is the whole
/// process's.
fn cube_after(world: &mut World, before: usize) -> Entity {
    for i in 0..before {
        let filler = world.spawn();
        world.insert(filler, Name(format!("Filler {i}")));
    }
    let cube = world.spawn();
    let (mesh, place) = unlit_cube([1.0; 4], 0.0);
    world.insert(cube, Name("Broken".into()));
    world.insert(cube, mesh);
    world.insert(cube, place);
    cube
}

/// Moves `entity` of `world` to where nothing can be drawn: a translation
/// that is not finite (a scene file's is repaired as it is read, so it is
/// broken after).
fn break_it(world: &mut World, entity: Entity) {
    let moved = world.get_mut::<Transform3D>(entity).expect("placed");
    moved.translation.x = f32::NAN;
}

/// The side world `id`'s cube named "Broken", broken.
fn break_side(app: &mut App, id: SideWorldId) -> Entity {
    let side = &mut app.side_worlds.worlds.get_mut(&id).expect("open").world;
    let cube = named(side, "Broken")[0];
    break_it(side, cube);
    cube
}

/// The line said about `entity`'s transform.
fn about(entity: Entity) -> String {
    format!("{entity:?}'s 3D transform is not finite")
}

/// The editor's 3D view from six metres back, `merged` in it.
fn view(merged: Vec<MergedWorld3D>) -> EditorView3D {
    EditorView3D {
        placement: Affine3A::from_translation(Vec3::new(0.0, 0.0, 6.0)),
        projection: Projection3D::default(),
        preview: Preview3D::OFF,
        overlay: Overlay3D::NONE,
        picks: Vec::new(),
        selection: Selection3D::empty(Outline3D {
            primary: [1.0; 4],
            other: [1.0; 4],
            width: 2.0,
        }),
        inset: None,
        merged,
    }
}

/// How many lines `scenario` had said its needle, read frame by frame —
/// tried afresh, up to five times, when other tests' lines crowded some
/// out of the log's ring unread; `None` without an adapter.
fn said_in(mut scenario: impl FnMut() -> Option<Heard>) -> Option<usize> {
    for _ in 0..5 {
        let heard = scenario()?;
        if heard.missed == 0 {
            return Some(said(&heard.lines, &heard.needle));
        }
        eprintln!("{} lines let go unread; again", heard.missed);
    }
    panic!("other tests' lines crowded the log five times over");
}

/// What a scenario logged while it drew, and what it listens for.
struct Heard {
    needle: String,
    lines: Vec<LogLine>,
    missed: u64,
}

/// Lines logged while `frames` run, read after each.
fn hear(needle: String, frames: usize, mut frame: impl FnMut(usize)) -> Heard {
    let mut capture = crate::logging::capture();
    let mut lines = Vec::new();
    for i in 0..frames {
        frame(i);
        lines.extend(capture.drain());
    }
    Heard {
        needle,
        lines,
        missed: capture.missed(),
    }
}

/// A side cube whose transform is not finite, merged into the view,
/// while a render-texture camera's shot rebuilds the list first each
/// frame, for 60 frames.
fn merged_beside_a_render_texture() -> Option<Heard> {
    let mut session = Headless::new(App::default().with_asset_root(assets()));
    // A camera drawing into a render texture: a shot each frame, before
    // the view, that merges nothing.
    let world = session.world_mut();
    let camera = world.spawn();
    world.insert(camera, Camera3D::default());
    world.insert(
        camera,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 6.0)),
    );
    world.insert(
        camera,
        CameraTarget::new(AssetPath::new("textures/screen.rendertexture.ron").expect("valid")),
    );
    let mine = world.spawn();
    let (mesh, place) = unlit_cube([0.2, 0.5, 0.9, 1.0], -1.2);
    world.insert(mine, mesh);
    world.insert(mine, place);
    let file = loaded(&session, |side: &mut World| {
        cube_after(side, 47);
    });
    let side = session
        .open_side_world(&SideWorldSource::Loaded(file))
        .expect("a scene read opens");
    ready(session.screenshot(SIZE, SIZE))?;
    let mut app = session.into_app();
    let cube = break_side(&mut app, side);
    let asked = view(vec![MergedWorld3D::at_strength(side, 1.0)]);
    let heard = hear(about(cube), 60, |_| {
        frame_textures(&mut app, SIZE);
        view_draw(&mut app, &asked, SIZE);
    });
    assert!(
        app.world
            .get::<CameraTarget>(camera)
            .is_some_and(|t| t.handle.is_some()),
        "the render texture resolved, so its shot was drawn"
    );
    Some(heard)
}

#[test]
fn a_broken_merged_entity_is_said_once_though_a_render_texture_draws_each_frame() {
    crate::logging::init_captured();
    if let Some(count) = said_in(merged_beside_a_render_texture) {
        assert_eq!(count, 1, "said once over 60 frames");
    }
}

/// The app's broken cube and a side world's at the same index, the app's
/// drawn by the editor's view and the side world's alone, for 30 frames.
fn drawn_alone_beside_the_app() -> Option<Heard> {
    let mut session = Headless::new(App::default().with_asset_root(assets()));
    let mine = cube_after(session.world_mut(), 53);
    let file = loaded(&session, |side: &mut World| {
        cube_after(side, 53);
        // Something whole to frame.
        let whole = side.spawn();
        let (mesh, place) = unlit_cube([1.0; 4], 2.0);
        side.insert(whole, mesh);
        side.insert(whole, place);
    });
    let side = session
        .open_side_world(&SideWorldSource::Loaded(file))
        .expect("a scene read opens");
    ready(session.screenshot(SIZE, SIZE))?;
    let mut app = session.into_app();
    break_it(&mut app.world, mine);
    let theirs = break_side(&mut app, side);
    assert_eq!(theirs, mine, "the two share an index");
    let asked = view(Vec::new());
    let output = target(&app, SIZE);
    Some(hear(about(mine), 30, |frame| {
        view_draw(&mut app, &asked, SIZE);
        assert!(app.draw_side_world(side, &output), "frame {frame}: drawn");
    }))
}

#[test]
fn a_problem_in_a_world_drawn_alone_is_its_own() {
    crate::logging::init_captured();
    if let Some(count) = said_in(drawn_alone_beside_the_app) {
        assert_eq!(
            count, 2,
            "once for the app's, once for the side world's, over 30 frames"
        );
    }
}
