//! A side world merged into the editor's 3D view: at its tint and its
//! placement, never picked, never outlined.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_render::render3d::{Outline3D, Overlay3D, Tonemap};
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::{Camera3D, Projection3D};

use super::helpers::{assets, encode, loaded, near, pick, pixel_of, ready, unlit_cube, view_draw};
use super::SIZE;
use crate::app::draw::{EditorView3D, PickRequest3D, Selection3D};
use crate::app::headless::Headless;
use crate::app::side_world::{MergedWorld3D, SideWorldId, SideWorldSource};
use crate::app::App;
use crate::Screenshot;

/// The side cube's colour, linear.
const COLOUR: [f32; 3] = [0.8, 0.6, 0.4];

/// Where the view stands: six metres back, looking down −Z.
fn placement() -> Affine3A {
    Affine3A::from_translation(Vec3::new(0.0, 0.0, 6.0))
}

/// An app whose world holds a camera — its first entity — and a cube at
/// x −1.2; a side world holding a cube of [`COLOUR`] at x 1.2, its first.
/// `None` without an adapter.
fn scene() -> Option<(App, Entity, Entity, SideWorldId)> {
    let mut session = Headless::new(App::default().with_asset_root(assets()));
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
    let (mesh, place) = unlit_cube([0.2, 0.5, 0.9, 1.0], -1.2);
    world.insert(mine, mesh);
    world.insert(mine, place);
    let file = loaded(&session, |side: &mut World| {
        let entity = side.spawn();
        let (mesh, place) = unlit_cube([COLOUR[0], COLOUR[1], COLOUR[2], 1.0], 1.2);
        side.insert(entity, mesh);
        side.insert(entity, place);
    });
    let side = session
        .open_side_world(&SideWorldSource::Loaded(file))
        .expect("a scene read opens");
    ready(session.screenshot(SIZE, SIZE))?;
    Some((session.into_app(), camera, mine, side))
}

/// The view from [`placement`], `merged` in it, `primary` outlined
/// magenta.
fn view(merged: MergedWorld3D, primary: Vec<Entity>) -> EditorView3D {
    let mut selection = Selection3D::empty(Outline3D {
        primary: [1.0, 0.0, 1.0, 1.0],
        other: [1.0, 0.0, 1.0, 1.0],
        width: 3.0,
    });
    selection.primary = primary;
    EditorView3D {
        placement: placement(),
        projection: Projection3D::default(),
        preview: Preview3D::OFF,
        overlay: Overlay3D::NONE,
        picks: Vec::new(),
        selection,
        inset: None,
        merged: vec![merged],
    }
}

/// Where `point` lands in the view from [`placement`].
fn pixel(point: Vec3) -> Vec2 {
    pixel_of(&Projection3D::default(), placement(), point, SIZE)
}

/// `shot`'s pixel at `at`.
fn at(shot: &Screenshot, at: Vec2) -> [u8; 4] {
    shot.pixel(at.x as u32, at.y as u32)
        .expect("on the picture")
}

/// The 8-bit sRGB pixel a linear colour is drawn as.
fn rgb(linear: [f32; 3]) -> [u8; 4] {
    let [r, g, b] = encode(linear);
    [r, g, b, 255]
}

#[test]
fn a_merged_world_is_drawn_at_its_tint_and_never_picked() {
    let Some((mut app, _, mine, side)) = scene() else {
        return;
    };
    let side_pixel = pixel(Vec3::new(1.2, 0.0, 0.5));
    let mine_pixel = pixel(Vec3::new(-1.2, 0.0, 0.5));
    let mut asked = view(MergedWorld3D::at_strength(side, 1.0), Vec::new());
    let full = at(&view_draw(&mut app, &asked, SIZE), side_pixel);
    asked.merged = vec![MergedWorld3D::at_strength(side, 0.5)];
    let half = at(&view_draw(&mut app, &asked, SIZE), side_pixel);
    assert!(near(full, rgb(COLOUR), 4), "full {full:?}");
    // Halved in linear light: about 73% as bright once encoded.
    let halved = COLOUR.map(|c| c * 0.5);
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
fn a_merged_world_stands_at_its_placement() {
    let Some((mut app, _, _, side)) = scene() else {
        return;
    };
    // A metre up and turned a quarter about Y: the cube at x 1.2 stands
    // at (0, 1, −1.2), its face toward the view at z −0.7.
    let placed = Affine3A::from_translation(Vec3::new(0.0, 1.0, 0.0))
        * Affine3A::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let asked = view(
        MergedWorld3D::at_strength(side, 1.0).with_placement(placed),
        Vec::new(),
    );
    let shot = view_draw(&mut app, &asked, SIZE);
    let there = at(&shot, pixel(Vec3::new(0.0, 1.0, -0.7)));
    assert!(near(there, rgb(COLOUR), 4), "where it stands: {there:?}");
    let left = at(&shot, pixel(Vec3::new(1.2, 0.0, 0.5)));
    assert!(!near(left, rgb(COLOUR), 16), "where it stood: {left:?}");
}

#[test]
fn a_merged_world_is_never_outlined_though_its_entities_share_the_selected() {
    let Some((mut app, camera, mine, side)) = scene() else {
        return;
    };
    // The side cube is its world's first entity, as the camera is the
    // app's: the same index and generation.
    let side_cube = app
        .side_worlds
        .get(side)
        .expect("open")
        .world
        .entities()
        .next()
        .expect("its cube");
    assert_eq!(side_cube, camera, "the two collide");
    let magenta = |shot: &Screenshot| {
        shot.rgba
            .chunks(4)
            .filter(|p| p[0] > 200 && p[1] < 60 && p[2] > 200)
            .count()
    };
    let merged = MergedWorld3D::at_strength(side, 1.0);
    let camera_selected = magenta(&view_draw(&mut app, &view(merged, vec![camera]), SIZE));
    assert_eq!(camera_selected, 0, "the side cube outlined as the camera");
    let mine_selected = magenta(&view_draw(&mut app, &view(merged, vec![mine]), SIZE));
    assert!(
        mine_selected > 20,
        "the app's own outlined: {mine_selected}"
    );
}
