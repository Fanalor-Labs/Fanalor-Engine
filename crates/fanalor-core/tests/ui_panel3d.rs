//! A UI panel in the 3D world through the engine's own frame, headless
//! (stage 179a): its UI laid out on its own points, seen square on through
//! an orthographic camera that puts 400 pixels in a metre; drawn into its
//! texture only when what it shows changed; shrunk past 2048 a side and
//! said once; one-sided and two-sided from behind. Skips without a GPU
//! adapter, unless `FANALOR_REQUIRE_GPU` is set.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

use std::cell::Cell;
use std::f32::consts::PI;
use std::path::PathBuf;
use std::rc::Rc;

use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_render::render3d::Tonemap;
use fanalor_scene::{
    hierarchy, Camera3D, CameraClear, Projection3D, SceneId, Sprite2D, Text, Transform3D, UiButton,
    UiPanel3D, UiRect,
};

/// Set to `1`, a machine with no GPU adapter fails instead of skipping.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";
const FRAME: f32 = 1.0 / 60.0;
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

fn spawn(world: &mut World) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    e
}

/// A camera 5 m in front of the origin looking down −Z — or behind it,
/// looking down +Z — drawing flat colours over a dark blue.
fn camera(world: &mut World, behind: bool) -> Entity {
    let e = spawn(world);
    let placement = if behind {
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -5.0))
            .with_rotation(Quat::from_rotation_y(PI))
    } else {
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 5.0))
    };
    world.insert(e, placement);
    world.insert(
        e,
        Camera3D {
            tonemap: Tonemap::None,
            clear: CameraClear::Color([0.05, 0.1, 0.3, 1.0]),
            ..Camera3D::default()
        },
    );
    e
}

/// Points the camera so a shot `height` pixels tall holds 400 a metre.
fn frame_400_a_metre(world: &mut World, camera: Entity, height: u32) {
    let camera = world.get_mut::<Camera3D>(camera).expect("a camera");
    camera.projection = Projection3D::orthographic(height as f32 / 800.0);
}

/// A 1 × 0.5 m panel at the origin facing +Z, 400 pixels a metre.
fn panel(world: &mut World, panel: UiPanel3D) -> Entity {
    let e = spawn(world);
    world.insert(e, Transform3D::from_translation(Vec3::ZERO));
    world.insert(e, panel);
    e
}

/// A coloured rect under `parent`.
fn rect(world: &mut World, parent: Option<Entity>, rect: UiRect, color: [f32; 4]) -> Entity {
    let e = spawn(world);
    world.insert(e, rect);
    world.insert(e, Sprite2D::new(color));
    if let Some(parent) = parent {
        hierarchy::set_parent(world, e, parent).expect("parented");
    }
    e
}

fn red_corner(world: &mut World, on: Entity) -> Entity {
    rect(
        world,
        Some(on),
        UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(100.0, 50.0)),
        RED,
    )
}

/// The shot, or `None` with no adapter where that is allowed.
fn shot(session: &mut Headless, (width, height): (u32, u32), name: &str) -> Option<Screenshot> {
    let shot = match session.screenshot(width, height) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            assert!(
                std::env::var(REQUIRE_GPU).is_err(),
                "{REQUIRE_GPU} is set and there is no GPU adapter"
            );
            eprintln!("no GPU adapter; skipping");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        let path = PathBuf::from(dir).join(format!("{name}.png"));
        shot.save_png(&path).expect("the picture is written");
    }
    Some(shot)
}

/// The smallest box holding every pixel of `color` — one channel full,
/// the others dark: `(x0, y0, x1, y1)`, the far edges past the last pixel.
fn bounds(shot: &Screenshot, color: [f32; 4]) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in 0..shot.height {
        for x in 0..shot.width {
            let p = shot.pixel(x, y).expect("on the picture");
            let is = (0..3).all(|i| {
                if color[i] > 0.5 {
                    p[i] > 200
                } else {
                    p[i] < 60
                }
            });
            if is {
                found = Some(match found {
                    None => (x, y, x + 1, y + 1),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
                });
            }
        }
    }
    found
}

fn within_one(got: (u32, u32, u32, u32), want: (u32, u32, u32, u32)) {
    let (g, w) = (
        [got.0, got.1, got.2, got.3],
        [want.0, want.1, want.2, want.3],
    );
    assert!(
        g.iter().zip(&w).all(|(g, w)| g.abs_diff(*w) <= 1),
        "{got:?}, wanted {want:?} ± 1"
    );
}

#[test]
fn a_red_corner_is_100_by_50_pixels_at_the_panels_top_left() {
    let mut app = App::default();
    let world = &mut app.world;
    let eye = camera(world, false);
    frame_400_a_metre(world, eye, 400);
    let on = panel(world, UiPanel3D::new(Vec2::new(1.0, 0.5)));
    red_corner(world, on);
    let mut session = Headless::new(app);
    session.step(1, FRAME);
    let Some(shot) = shot(&mut session, (600, 400), "ui-panel3d-corner") else {
        return;
    };
    // 1.5 × 1 m on 600 × 400: the panel spans x 100..500, y 100..300.
    let red = bounds(&shot, RED).expect("the red block shows");
    within_one(red, (100, 100, 200, 150));
}

#[test]
fn a_panels_points_are_its_own_whatever_the_window_and_hud_scale() {
    let asked: Rc<Cell<Option<f32>>> = Rc::default();
    let wanted = asked.clone();
    let mut app = App::default().with_update(move |tick| {
        if let Some(scale) = wanted.take() {
            tick.ui.set_scale(scale);
        }
    });
    let world = &mut app.world;
    let eye = camera(world, false);
    let on = panel(world, UiPanel3D::new(Vec2::new(1.0, 0.5)));
    rect(world, Some(on), UiRect::stretched(10.0), GREEN);
    // A 100-point square on the screen, 16 points in: the HUD, which does
    // scale.
    rect(
        world,
        None,
        UiRect::pinned(Vec2::ZERO, Vec2::splat(16.0), Vec2::splat(100.0)),
        BLUE,
    );
    let mut session = Headless::new(app);
    session.step(1, FRAME);
    let mut huds = Vec::new();
    for (size, scale, name) in [
        ((600, 400), None, "ui-panel3d-600"),
        ((1200, 800), None, "ui-panel3d-1200"),
        ((1200, 800), Some(1.5), "ui-panel3d-1200-hud-1.5"),
    ] {
        if scale.is_some() {
            asked.set(scale);
        }
        // The window resized to the shot's size.
        session = session.with_screen(Vec2::new(size.0 as f32, size.1 as f32));
        frame_400_a_metre(session.world_mut(), eye, size.1);
        // A scale a tick sets is the screen's from the frame after.
        session.step(2, FRAME);
        let Some(shot) = shot(&mut session, size, name) else {
            return;
        };
        let (x0, y0, x1, y1) = bounds(&shot, GREEN).expect("the panel's rect shows");
        assert!(
            (x1 - x0).abs_diff(380) <= 1 && (y1 - y0).abs_diff(180) <= 1,
            "{name}: {} × {}, wanted 380 × 180",
            x1 - x0,
            y1 - y0
        );
        // Centred: the panel is the middle 400 × 200 pixels.
        let (cx, cy) = (size.0 / 2, size.1 / 2);
        within_one((x0, y0, x1, y1), (cx - 190, cy - 90, cx + 190, cy + 90));
        let (hx0, _, hx1, _) = bounds(&shot, BLUE).expect("the HUD shows");
        huds.push(hx1 - hx0);
    }
    // The HUD square did scale with the HUD's scale.
    let (before, after) = (huds[1] as f32, huds[2] as f32);
    assert!(
        (after - before * 1.5).abs() <= 2.0,
        "the HUD at 1.5: {before} → {after}"
    );
}

#[test]
fn a_panel_is_drawn_again_only_when_its_ui_changed() {
    let mut app = App::default();
    let world = &mut app.world;
    let eye = camera(world, false);
    frame_400_a_metre(world, eye, 64);
    let on = panel(world, UiPanel3D::new(Vec2::new(1.0, 0.5)));
    let label = spawn(world);
    world.insert(
        label,
        UiRect::pinned(Vec2::ZERO, Vec2::splat(8.0), Vec2::new(300.0, 40.0)),
    );
    world.insert(label, Text::new("Ready"));
    hierarchy::set_parent(world, label, on).expect("parented");
    let button = rect(
        world,
        Some(on),
        UiRect::pinned(Vec2::ZERO, Vec2::new(8.0, 100.0), Vec2::new(120.0, 40.0)),
        [0.5, 0.5, 0.5, 1.0],
    );
    world.insert(button, UiButton::default());
    let mut session = Headless::new(app);
    let frames = |session: &mut Headless, n: u32| {
        for _ in 0..n {
            session.step(1, FRAME);
            if shot(session, (64, 64), "ui-panel3d-count").is_none() {
                return false;
            }
        }
        true
    };
    if !frames(&mut session, 60) {
        return;
    }
    assert_eq!(
        session.ui_panel_draws(),
        1,
        "a still panel: once in 60 frames"
    );

    session
        .world_mut()
        .get_mut::<Text>(label)
        .expect("the label")
        .content = "Go!".into();
    frames(&mut session, 10);
    assert_eq!(session.ui_panel_draws(), 2, "its text changed: once more");

    // The face a hovered button changes to, as 179a can show one: the
    // colour its face wears now.
    session
        .world_mut()
        .get_mut::<UiButton>(button)
        .expect("the button")
        .normal = [0.9, 0.7, 0.1, 1.0];
    frames(&mut session, 10);
    assert_eq!(session.ui_panel_draws(), 3, "its button's face: once more");
}

#[test]
fn a_panel_past_2048_a_side_is_drawn_at_2048_and_said_once() {
    fanalor_core::logging::init(false);
    let mut app = App::default();
    let world = &mut app.world;
    let eye = camera(world, false);
    frame_400_a_metre(world, eye, 64);
    // 12.5 m at 400 a metre: 5000 × 5000 pixels asked.
    let big = panel(world, UiPanel3D::new(Vec2::splat(12.5)));
    red_corner(world, big);
    let mut session = Headless::new(app);
    session.take_logs();
    for _ in 0..3 {
        session.step(1, FRAME);
        if shot(&mut session, (64, 64), "ui-panel3d-big").is_none() {
            return;
        }
    }
    let said: Vec<_> = session
        .take_logs()
        .into_iter()
        .filter(|line| line.message.contains(&format!("{big:?}")))
        .map(|line| line.message)
        .collect();
    assert_eq!(said.len(), 1, "said once: {said:?}");
    assert!(
        said[0].contains("5000 × 5000") && said[0].contains("2048 × 2048"),
        "{}",
        said[0]
    );
    assert_eq!(session.ui_panel_draws(), 1);
}

#[test]
fn from_behind_one_side_shows_nothing_and_two_sides_mirror() {
    for double_sided in [false, true] {
        let mut app = App::default();
        let world = &mut app.world;
        let eye = camera(world, true);
        frame_400_a_metre(world, eye, 400);
        let on = panel(
            world,
            UiPanel3D::new(Vec2::new(1.0, 0.5)).with_double_sided(double_sided),
        );
        red_corner(world, on);
        let mut session = Headless::new(app);
        session.step(1, FRAME);
        let name = format!("ui-panel3d-behind-{double_sided}");
        let Some(shot) = shot(&mut session, (600, 400), &name) else {
            return;
        };
        let red = bounds(&shot, RED);
        if double_sided {
            // The panel's left edge is on the right seen from behind.
            within_one(red.expect("the back shows"), (400, 100, 500, 150));
        } else {
            assert_eq!(red, None, "one-sided: no red from behind");
            // Not a pixel of the panel at all: the clear everywhere.
            let clear = shot.pixel(0, 0).expect("on the picture");
            let panel_pixels = (0..shot.height)
                .flat_map(|y| (0..shot.width).map(move |x| (x, y)))
                .filter(|&(x, y)| shot.pixel(x, y) != Some(clear))
                .count();
            assert_eq!(panel_pixels, 0, "one-sided: 0 panel pixels from behind");
        }
    }
}
