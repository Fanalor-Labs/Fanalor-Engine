//! Everything 0.7 draws, in one frame (stage 196): each part is tested alone
//! elsewhere, and here with all the others: at every quality, as the quality
//! changes in play, over a lost device, a scene change and a reload, in a
//! split screen, and for minutes without growing. On the strict headless
//! device any validation error panics. Skips without a GPU adapter, unless
//! `FANALOR_REQUIRE_GPU=1`.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod all_effects;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use all_effects::*;
use fanalor_core::{App, Game, GraphicsQuality, Headless, Screenshot, ScreenshotError, Tick};
use fanalor_render::glam::Vec3;
use fanalor_render::wgpu;
use fanalor_render::LiveResources;
use fanalor_scene::{
    Camera3D, Decal3D, LightShadows3D, ParticleEmitter3D, PointLight3D, Transform3D, Viewport,
};

const LEVELS: [GraphicsQuality; 3] = [
    GraphicsQuality::Low,
    GraphicsQuality::Medium,
    GraphicsQuality::High,
];

/// Draws at `quality`, no time passing.
fn at_quality(session: &mut Headless, quality: GraphicsQuality, name: &str) -> Option<Screenshot> {
    session.graphics_mut().set_quality(quality);
    session.step(1, 0.0);
    shoot(session, name)
}

/// Whether two pictures of one moment are the same, but for a few pixels at
/// the edge of a lamp's shadow: its tile may have been drawn into another
/// cell of the map, where a lookup's last bit rounds the other way.
fn same_but_for_cells(a: &Screenshot, b: &Screenshot) -> bool {
    let (differing, most) = (apart(a, b, 0), most_apart(a, b));
    if differing > 0 {
        eprintln!("{differing} pixels apart, by {most} at most");
    }
    differing <= 12 && most <= 16
}

/// The half of `shot` from column `from` on.
fn part(shot: &Screenshot, from: u32) -> Screenshot {
    let rgba = (0..shot.height)
        .flat_map(|y| (0..shot.width / 2).map(move |x| (from + x, y)))
        .flat_map(|(x, y)| shot.pixel(x, y).expect("on the picture"))
        .collect();
    Screenshot {
        width: shot.width / 2,
        height: shot.height,
        rgba,
    }
}

fn held(session: &Headless) -> LiveResources {
    let gpu = session.gpu().expect("drawn");
    gpu.live_resources().expect("counted")
}

#[test]
fn a_decal_and_a_lamps_shadow_lie_on_a_ground_of_layers_at_each_quality() {
    let root = root();
    let mut session = open(&root);
    for quality in LEVELS {
        let name = format!("all-{quality:?}");
        let Some(all) = at_quality(&mut session, quality, &name) else {
            return;
        };
        // The box's shadow in the lamp's light, past the box from the lamp.
        let shade = pixel_of(session.world(), Vec3::new(3.7, 0.0, 0.5));
        // The scorch's middle, on the grass.
        let scorched = pixel_of(session.world(), Vec3::new(-0.6, 0.0, 1.6));
        let scorch = named(session.world(), "Scorch");
        let lamp = named(session.world(), "Lamp");
        let world = session.world_mut();
        world.get_mut::<Decal3D>(scorch).expect("there").opacity = 0.0;
        world.get_mut::<PointLight3D>(lamp).expect("there").shadows = None;
        let bare = at_quality(&mut session, quality, &format!("{name}-bare")).expect("drawn");
        let (under, grass) = (around(&all, scorched), around(&bare, scorched));
        assert!(under < grass * 0.8, "{name}: {under} scorched, {grass} not");
        let (dark, lit) = (around(&all, shade), around(&bare, shade));
        if quality == GraphicsQuality::Low {
            assert_eq!(dark, lit, "{name}: no lamp casts");
        } else {
            assert!(dark < lit * 0.8, "{name}: {dark} in the shade, {lit} lit");
        }
        let world = session.world_mut();
        world.get_mut::<Decal3D>(scorch).expect("there").opacity = 1.0;
        world.get_mut::<PointLight3D>(lamp).expect("there").shadows =
            Some(LightShadows3D::default());
        let again = at_quality(&mut session, quality, &name).expect("drawn");
        assert!(same_but_for_cells(&all, &again), "{name}: as it was");
    }
}

#[test]
fn the_quality_changes_in_play_with_every_effect_on_screen() {
    let root = root();
    let mut session = open(&root);
    let Some(high) = at_quality(&mut session, GraphicsQuality::High, "play-high") else {
        return;
    };
    let alive = |session: &Headless| -> usize {
        session
            .world()
            .query::<ParticleEmitter3D>()
            .map(|(_, e)| e.alive())
            .sum()
    };
    let before = alive(&session);
    for quality in LEVELS.into_iter().cycle().take(12) {
        at_quality(&mut session, quality, "play-hurried").expect("drawn");
    }
    let again = at_quality(&mut session, GraphicsQuality::High, "play-high-again").expect("drawn");
    assert_eq!(apart(&high, &again, 0), 0, "high again, to the bit");
    assert_eq!(alive(&session), before, "no particle came or went");

    // Time passing now: what a level holds is the same each time round.
    let mut first: Vec<LiveResources> = Vec::new();
    for round in 0..4 {
        for (i, quality) in LEVELS.into_iter().enumerate() {
            session.graphics_mut().set_quality(quality);
            for _ in 0..5 {
                session.step(2, FRAME);
                shoot(&mut session, "play-on").expect("drawn");
            }
            let holds = held(&session);
            match first.get(i) {
                // The first round makes each level's pipelines.
                Some(first) if round > 1 => assert_eq!(*first, holds, "{quality:?} in {round}"),
                Some(_) => first[i] = holds,
                None => first.push(holds),
            }
        }
    }
}

#[test]
fn a_lost_device_gives_the_same_yard_back() {
    let root = root();
    let mut session = open(&root);
    for quality in LEVELS {
        let Some(healthy) = at_quality(&mut session, quality, "lost-before") else {
            return;
        };
        let gpu = session.gpu().expect("drawn");
        gpu.device().destroy();
        let _ = gpu.poll(wgpu::PollType::Poll);
        assert!(gpu.is_lost());
        let start = Instant::now();
        let again = loop {
            match session.screenshot(WIDTH, HEIGHT) {
                Ok(shot) => break shot,
                // A loss soon after the last waits before it tries.
                Err(ScreenshotError::DeviceLost) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => panic!("{quality:?}: {e}"),
            }
            assert!(start.elapsed() < Duration::from_secs(30), "{quality:?}");
        };
        assert!(
            same_but_for_cells(&healthy, &again),
            "{quality:?}: as it was"
        );
    }
}

/// Goes where it is told: in one frame, or over several as the flag says.
struct Goes(Rc<RefCell<Option<(&'static str, bool)>>>);

impl Game for Goes {
    fn update(&mut self, tick: &mut Tick<'_>) {
        match self.0.borrow_mut().take() {
            Some((scene, true)) => tick.change_scene(&path(scene), None),
            Some((scene, false)) => tick.load_scene(&path(scene)),
            None => {}
        }
    }
}

#[test]
fn leaving_the_yard_and_coming_back_leaves_nothing_behind() {
    let root = root();
    let next = Rc::new(RefCell::new(None));
    let app = App::default()
        .with_asset_root(root.to_path_buf())
        .with_game(Goes(next.clone()));
    let mut session = Headless::open(app, &path(YARD)).expect("the yard loads");
    let mut visit = |scene: &'static str, over_frames: bool, name: &str| {
        *next.borrow_mut() = Some((scene, over_frames));
        for _ in 0..30 {
            session.step(1, FRAME);
            // The rest of a frame, in which the load pool reads.
            std::thread::sleep(Duration::from_millis(1));
        }
        let shot = shoot(&mut session, name)?;
        // What nothing has drawn with for a while is let go of.
        for _ in 0..3 {
            session.step(1, 0.0);
            shoot(&mut session, name);
        }
        Some((shot, held(&session), session.world().entity_count()))
    };
    let mut first = Vec::new();
    for round in 0..6 {
        for (i, (scene, name)) in [(EMPTY, "left"), (YARD, "back")].into_iter().enumerate() {
            let Some((shot, holds, entities)) = visit(scene, round % 2 == 1, name) else {
                return;
            };
            if round == 2 {
                first.push((shot, holds, entities));
            } else if round > 2 {
                let (was, held, had) = &first[i];
                assert_eq!(entities, *had, "{scene}, round {round}");
                assert_eq!(holds, *held, "{scene}, round {round}");
                assert!(apart(was, &shot, 48) < 2000, "{scene}, round {round}");
            }
        }
    }
}

#[test]
fn files_saved_under_the_yard_are_drawn_and_put_back() {
    let root = root();
    let mut session = open(&root);
    let Some(before) = shoot(&mut session, "reload-before") else {
        return;
    };
    let mut change = |file: &str, edit: &dyn Fn(Vec<u8>) -> Vec<u8>| {
        let on_disk = root.join(file);
        let was = std::fs::read(&on_disk).expect("read");
        for (bytes, back) in [(edit(was.clone()), false), (was, true)] {
            std::fs::write(&on_disk, bytes).expect("written");
            session.reload(&path(file));
            // A layer is written, and a picture's levels made, off the frame.
            let start = Instant::now();
            loop {
                session.step(1, 0.0);
                let shot = shoot(&mut session, "reload-now").expect("drawn");
                let differing = apart(&before, &shot, 0);
                if (differing == 0) == back {
                    break;
                }
                let late = start.elapsed() > Duration::from_secs(20);
                assert!(!late, "{file}, back {back}: {differing} pixels differ");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    };
    let text = |from: &'static str, to: &'static str| {
        move |bytes: Vec<u8>| {
            let text = String::from_utf8(bytes).expect("text");
            assert!(text.contains(from), "{from} is in the file");
            text.replace(from, to).into_bytes()
        }
    };
    let red = |_| fanalor_testkit::png_bytes(64, 64, [200, 20, 20, 255]);
    change("textures/ground/grass.png", &red);
    change("textures/scorch.png", &red);
    change(
        "materials/ground.material.ron",
        &text("\"tiling_0\": Float(8.0)", "\"tiling_0\": Float(3.0)"),
    );
    change(
        "materials/sway.wgsl",
        &text("fn vertex_offset", "// saved\nfn vertex_offset"),
    );
}

#[test]
fn each_half_of_a_split_screen_is_its_cameras_own_picture() {
    let root = root();
    let mut session = open(&root);
    // 2D over the whole window would be another width in each.
    let world = session.world_mut();
    let flat: Vec<_> = world
        .query::<fanalor_scene::Camera2D>()
        .map(|(e, _)| e)
        .collect();
    for entity in flat {
        world.despawn(entity);
    }
    let first = named(session.world(), "Camera");
    let world = session.world_mut();
    let second = camera(world, Vec3::new(5.5, 2.0, 5.0), Vec3::new(1.0, 0.5, 0.0));
    let half = |x| Viewport {
        x,
        width: 0.5,
        ..Viewport::FULL
    };
    for quality in LEVELS {
        let alone = |session: &mut Headless, on, off| {
            let world = session.world_mut();
            for (entity, active) in [(on, true), (off, false)] {
                let camera = world.get_mut::<Camera3D>(entity).expect("a camera");
                (camera.active, camera.viewport) = (active, Viewport::FULL);
            }
            session.graphics_mut().set_quality(quality);
            session.step(1, 0.0);
            shoot_at(session, (WIDTH / 2, HEIGHT), "split-alone")
        };
        let Some(left) = alone(&mut session, first, second) else {
            return;
        };
        let right = alone(&mut session, second, first).expect("drawn");
        let world = session.world_mut();
        for (entity, x) in [(first, 0.0), (second, 0.5)] {
            let camera = world.get_mut::<Camera3D>(entity).expect("a camera");
            (camera.active, camera.viewport) = (true, half(x));
        }
        let name = format!("split-{quality:?}");
        let both = at_quality(&mut session, quality, &name).expect("drawn");
        for (alone, from) in [(&left, 0), (&right, WIDTH / 2)] {
            let half = part(&both, from);
            assert!(same_but_for_cells(alone, &half), "{name}, from {from}");
        }
    }
}

#[test]
fn minutes_of_play_hold_what_the_first_did() {
    let root = root();
    let mut session = open(&root);
    if shoot(&mut session, "long-first").is_none() {
        return;
    }
    let (fire, lamp) = (
        named(session.world(), "Fire"),
        named(session.world(), "Lamp"),
    );
    let print = Decal3D {
        size: Vec3::new(0.3, 0.4, 0.6),
        lifetime: Some(3.0),
        fade_out: 1.0,
        ..Decal3D::default()
    };
    // A minute a round, drawn once a second: a lamp carried about, a fire
    // let burst, and a print left each half second.
    let mut first = None;
    for round in 0..4 {
        for second in 0..60 {
            let turn = second as f32 * std::f32::consts::TAU / 60.0;
            let world = session.world_mut();
            world
                .get_mut::<Transform3D>(lamp)
                .expect("there")
                .translation = Vec3::new(2.0 * turn.cos(), 1.6, 2.0 * turn.sin());
            world
                .get_mut::<ParticleEmitter3D>(fire)
                .expect("there")
                .burst(5);
            for step in 0..2 {
                let at = Vec3::new(3.0 * turn.sin(), 0.0, step as f32);
                let world = session.world_mut();
                fanalor_scene::decal3d::leave(
                    world,
                    print.clone(),
                    Transform3D::from_translation(at),
                    256,
                );
                session.step(30, FRAME);
            }
            shoot(&mut session, "long").expect("drawn");
        }
        let now = (held(&session), session.world().entity_count());
        match first {
            None if round > 0 => first = Some(now),
            None => {}
            Some(first) => assert_eq!(first, now, "minute {round}"),
        }
    }
}
