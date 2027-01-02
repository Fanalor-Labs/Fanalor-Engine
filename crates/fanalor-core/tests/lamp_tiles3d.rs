//! When the point and spot lights' shadow tiles are drawn: once, then only
//! those whose light or a caster they see changed, and always when it did —
//! moved, hidden, swapped, its material or its picture changed, or cut out
//! by the time. Counted through the engine's own frame, headless; each
//! frame reached by drawing few tiles is also the frame a session started
//! there draws, to the bit, so none of them is stale. Skips without a GPU
//! adapter, unless `FANALOR_REQUIRE_GPU=1`.

mod lamps;

use fanalor_assets::{AssetPath, BuiltinMesh};
use fanalor_core::{Headless, ScreenshotError};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::wgpu;
use fanalor_scene::{
    Camera3D, Environment3D, MeshInstance3D, ParticleEmitter3D, PointLight3D, SpotLight3D,
    Transform3D,
};
use lamps::*;

/// What a test does to the world between two frames.
type Edit = Box<dyn FnOnce(&mut World)>;

/// What the hall's tests move and look for.
struct Hall {
    points: [Entity; 2],
    spots: [Entity; 4],
    /// Under the first spot alone.
    under_a_spot: Entity,
    /// Beside the first point light, along +X.
    beside_a_point: Entity,
}

/// A floor lit by two point lights 24 m apart and four spots between them
/// looking straight down, no light reaching another's ground.
fn hall(world: &mut World) -> Hall {
    cube(world, Vec3::new(0.0, -0.5, 0.0), Vec3::new(60.0, 1.0, 20.0));
    let points = [-16.0, 16.0].map(|x| point(world, Vec3::new(x, 2.0, 0.0), 5.0));
    let spots = [-7.5, -2.5, 2.5, 7.5].map(|x| {
        let at = Vec3::new(x, 4.0, 0.0);
        spot(world, (at, Vec3::new(x, 0.0, 0.0)), 25.0, 6.0)
    });
    let under_a_spot = cube(world, Vec3::new(-7.5, 1.0, 0.0), Vec3::splat(0.5));
    let beside_a_point = cube(world, Vec3::new(-13.5, 2.0, 0.0), Vec3::splat(0.5));
    camera(world, (Vec3::new(0.0, 14.0, 24.0), Vec3::ZERO), 60.0);
    Hall {
        points,
        spots,
        under_a_spot,
        beside_a_point,
    }
}

/// A session with its hall; `None` without an adapter, its first frame
/// drawn with every tile.
fn open(name: &str) -> Option<(Headless, Hall)> {
    let mut session = empty(fanalor_testkit::scratch_root().path());
    let hall = hall(session.world_mut());
    shoot(&mut session, name)?;
    assert_eq!(session.lamp_tiles_drawn(), 2 * 6 + 4, "every tile once");
    Some((session, hall))
}

/// How many tiles the next frame draws after `edit`; and that it is the
/// frame a session of its own draws of the same world.
fn after(session: &mut Headless, what: &str, edit: impl FnOnce(&mut World)) -> u64 {
    edit(session.world_mut());
    let before = session.lamp_tiles_drawn();
    let shot = shoot(session, &format!("tiles-{what}")).expect("drawn");
    let drawn = session.lamp_tiles_drawn() - before;
    // Every tile drawn for it: whatever the cells held is let go.
    let fresh = anew(session);
    assert_eq!(
        furthest(&shot, &fresh).0,
        0,
        "{what}: as drawn from nothing"
    );
    drawn
}

/// The world's frame with every tile drawn again, as on a new device.
fn anew(session: &mut Headless) -> fanalor_core::Screenshot {
    let copy = copy_of(session.world());
    let mut other = empty(fanalor_testkit::scratch_root().path());
    *other.world_mut() = copy;
    shoot(&mut other, "tiles-anew").expect("drawn")
}

/// The components a hall is made of, in the same entities' order.
fn copy_of(world: &World) -> World {
    let mut copy = World::new();
    for (entity, transform) in world.query::<Transform3D>() {
        let new = place(&mut copy, *transform);
        if let Some(c) = world.get::<MeshInstance3D>(entity) {
            copy.insert(new, c.clone());
        }
        if let Some(c) = world.get::<PointLight3D>(entity) {
            copy.insert(new, *c);
        }
        if let Some(c) = world.get::<SpotLight3D>(entity) {
            copy.insert(new, *c);
        }
        if let Some(c) = world.get::<Camera3D>(entity) {
            copy.insert(new, *c);
        }
        if let Some(c) = world.get::<Environment3D>(entity) {
            copy.insert(new, c.clone());
        }
    }
    copy
}

fn shift(entity: Entity, by: Vec3) -> impl FnOnce(&mut World) {
    move |world| {
        world
            .get_mut::<Transform3D>(entity)
            .expect("placed")
            .translation += by;
    }
}

#[test]
fn a_still_hall_draws_no_tile_twice_and_a_moved_box_only_those_that_see_it() {
    let Some((mut session, hall)) = open("tiles-hall") else {
        return;
    };
    assert_eq!(after(&mut session, "still", |_| {}), 0);
    // Time passing, and the camera moving, change no tile.
    session.step(3, 1.0 / 60.0);
    assert_eq!(after(&mut session, "later", |_| {}), 0);
    let looks = session
        .world()
        .query::<Camera3D>()
        .map(|(e, _)| e)
        .next()
        .expect("a camera");
    let aside = Vec3::new(0.5, 0.0, 0.0);
    assert_eq!(after(&mut session, "looks", shift(looks, aside)), 0);
    // One box under one spot; one beside a point light, in one of its
    // faces.
    let up = Vec3::new(0.0, 0.2, 0.0);
    assert_eq!(after(&mut session, "spot", shift(hall.under_a_spot, up)), 1);
    assert_eq!(
        after(&mut session, "face", shift(hall.beside_a_point, up)),
        1
    );
    assert_eq!(after(&mut session, "still-again", |_| {}), 0);
    // From one face into the next, both: where it was and where it is.
    let over = Vec3::new(-2.5, 2.0, 0.0);
    assert_eq!(
        after(&mut session, "faces", shift(hall.beside_a_point, over)),
        2
    );
    // A light: all it has.
    assert_eq!(after(&mut session, "point", shift(hall.points[1], up)), 6);
    assert_eq!(after(&mut session, "lamp", shift(hall.spots[2], up)), 1);
}

#[test]
fn whatever_changes_what_a_tile_shows_draws_it_again() {
    let Some((mut session, hall)) = open("tiles-changes") else {
        return;
    };
    let under = hall.under_a_spot;
    let edits: [(&str, u64, Edit); 9] = [
        (
            "turned",
            1,
            Box::new(move |w| {
                let t = w.get_mut::<Transform3D>(under).expect("placed");
                t.rotation = Quat::from_rotation_y(0.4);
            }),
        ),
        (
            "mesh",
            1,
            Box::new(move |w| mesh(w, under).mesh = BuiltinMesh::Sphere.into()),
        ),
        (
            "hidden",
            1,
            Box::new(move |w| mesh(w, under).cast_shadows = false),
        ),
        (
            "shown",
            1,
            Box::new(move |w| mesh(w, under).cast_shadows = true),
        ),
        (
            "layers",
            1,
            Box::new(move |w| {
                w.get_mut::<SpotLight3D>(hall.spots[0]).expect("lit").layers = 0b1;
                mesh(w, under).light_layers = 0b10;
            }),
        ),
        (
            "added",
            1,
            Box::new(|w| {
                cube(w, Vec3::new(2.5, 1.0, 0.5), Vec3::splat(0.4));
            }),
        ),
        (
            "gone",
            1,
            Box::new(move |w| {
                w.despawn(hall.beside_a_point);
            }),
        ),
        (
            "range",
            1,
            Box::new(move |w| {
                w.get_mut::<SpotLight3D>(hall.spots[3]).expect("lit").range = 7.0;
            }),
        ),
        (
            "angle",
            1,
            Box::new(move |w| {
                let light = w.get_mut::<SpotLight3D>(hall.spots[3]).expect("lit");
                light.outer_angle = 20.0;
                light.inner_angle = 10.0;
            }),
        ),
    ];
    for (what, tiles, edit) in edits {
        assert_eq!(after(&mut session, what, edit), tiles, "{what}");
        assert_eq!(after(&mut session, "still", |_| {}), 0, "after {what}");
    }
    // What a tile does not show does not: a light's colour and biases.
    let lamp = hall.points[0];
    let dims = after(&mut session, "dimmed", move |w| {
        let light = w.get_mut::<PointLight3D>(lamp).expect("lit");
        light.energy = 10.0;
        light.shadows = Some(fanalor_scene::LightShadows3D {
            bias: 0.7,
            normal_bias: 1.5,
        });
    });
    assert_eq!(dims, 0);
}

fn mesh(world: &mut World, entity: Entity) -> &mut MeshInstance3D {
    world.get_mut::<MeshInstance3D>(entity).expect("a mesh")
}

/// A box under a spot of its own cut out by `shader`.
fn cut_out(shader: &str) -> (fanalor_testkit::Scratch, Headless) {
    let root = fanalor_testkit::scratch_root();
    std::fs::write(root.join("cut.wgsl"), shader).expect("written");
    std::fs::write(
        root.join("cut.material.ron"),
        r#"(version: 1, domain: Surface, shader: "cut.wgsl", standard: (alpha: Mask(0.5)))"#,
    )
    .expect("written");
    let mut session = empty(root.path());
    let world = session.world_mut();
    cube(world, Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
    let leaf = cube(world, Vec3::new(0.0, 2.0, 0.0), Vec3::new(1.0, 0.1, 1.0));
    mesh(world, leaf).material = Some(AssetPath::new("cut.material.ron").expect("a path"));
    spot(world, (Vec3::new(0.0, 4.0, 0.0), Vec3::ZERO), 30.0, 8.0);
    camera(world, (Vec3::new(0.0, 3.0, 6.0), Vec3::ZERO), 60.0);
    (root, session)
}

#[test]
fn a_cut_out_that_reads_the_time_is_drawn_every_frame_and_a_still_one_once() {
    let hole = |when: &str| {
        format!(
            "fn surface(in: SurfaceInput) -> Surface {{
                var s = standard_surface(in);
                s.alpha = select(1.0, 0.0, {when});
                return s;
            }}"
        )
    };
    // A headless run's shader time stands still; what matters is that it
    // may not. `fanalor-render`'s `headless_lamp_shadows3d.rs` moves it.
    let (_root, mut session) = cut_out(&hole("in.time > 0.5"));
    if shoot(&mut session, "tiles-time").is_none() {
        return;
    }
    let spot_on_the_floor = pixel_of(session.world(), Vec3::ZERO);
    for frame in 1..4 {
        shoot(&mut session, "tiles-time").expect("drawn");
        assert_eq!(session.lamp_tiles_drawn(), 1 + frame, "every frame");
    }

    let (root, mut session) = cut_out(&hole("in.uv.x > 2.0"));
    let whole = shoot(&mut session, "tiles-cut-0").expect("drawn");
    session.step(1, 1.0);
    shoot(&mut session, "tiles-cut").expect("drawn");
    assert_eq!(session.lamp_tiles_drawn(), 1, "the time changes nothing");
    // Its shader edited under the session: drawn by the new one.
    std::fs::write(root.join("cut.wgsl"), hole("in.uv.x >= 0.0")).expect("written");
    session.reload(&AssetPath::new("cut.wgsl").expect("a path"));
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        session.step(1, 1.0 / 60.0);
        let shot = shoot(&mut session, "tiles-cut-1").expect("drawn");
        if sum(&shot, spot_on_the_floor) > sum(&whole, spot_on_the_floor) * 2 {
            break;
        }
        assert!(
            std::time::Instant::now() < limit,
            "the edited cut-out's shadow never went"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let settled = session.lamp_tiles_drawn();
    shoot(&mut session, "tiles-cut-1").expect("drawn");
    assert_eq!(session.lamp_tiles_drawn(), settled);
}

#[test]
fn a_cutoff_that_moves_casts_as_a_session_started_there() {
    let root = fanalor_testkit::scratch_root();
    // Its alpha rises from one side to the other.
    let png = fanalor_testkit::png_bytes_with(128, 128, |x, _| [255, 255, 255, (x * 2) as u8]);
    std::fs::write(root.join("fade.png"), png).expect("written");
    let cut_at = |cutoff: f32| {
        let material = format!(
            "(version: 1, domain: Surface, standard: (alpha: Mask({cutoff}), \
             base_color_texture: \"fade.png\"))"
        );
        std::fs::write(root.join("fade.material.ron"), material).expect("written");
    };
    cut_at(0.2);
    let path = AssetPath::new("fade.material.ron").expect("a path");
    let start = || {
        let mut session = empty(root.path());
        let world = session.world_mut();
        cube(world, Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
        let sheet = cube(world, Vec3::new(0.0, 2.0, 0.0), Vec3::new(2.0, 0.1, 2.0));
        mesh(world, sheet).material = Some(path.clone());
        spot(world, (Vec3::new(0.0, 4.0, 0.0), Vec3::ZERO), 40.0, 8.0);
        camera(world, (Vec3::new(0.0, 3.0, 6.0), Vec3::ZERO), 60.0);
        session
    };
    let mut session = start();
    let Some(mut last) = shoot(&mut session, "tiles-fade") else {
        return;
    };
    for cutoff in [0.4, 0.6, 0.8] {
        cut_at(cutoff);
        session.reload(&path);
        session.step(1, 1.0 / 60.0);
        let moved = shoot(&mut session, "tiles-fade").expect("drawn");
        assert!(furthest(&last, &moved).0 > 20, "{cutoff}: less casts");
        let there = shoot(&mut start(), "tiles-fade-anew").expect("drawn");
        // Each tile drawn again takes the next cell of the layer, so the two
        // are read at other coordinates, which round otherwise on some
        // adapters: one level on a shadow's edge. A cutoff apart is over 20.
        assert!(furthest(&moved, &there).0 <= 1, "{cutoff}");
        last = moved;
    }
    let drawn = session.lamp_tiles_drawn();
    assert_eq!(drawn, 4, "once a cutoff");
    shoot(&mut session, "tiles-fade").expect("drawn");
    assert_eq!(session.lamp_tiles_drawn(), drawn);
}

#[test]
fn a_surface_shaped_by_a_layer_casts_as_a_session_started_with_it() {
    let cut = "fn surface(in: SurfaceInput) -> Surface {
        var s = standard_surface(in);
        s.alpha = textureSample(leaves, surface_sampler, in.uv, 1).r;
        return s;
    }";
    let moved = "fn vertex_offset(in: VertexInput) -> vec3<f32> {
        let by = textureSampleLevel(leaves, surface_sampler, vec2<f32>(0.5), 1, 0.0).r;
        return vec3<f32>(by * 1.5, 0.0, 0.0);
    }
    fn surface(in: SurfaceInput) -> Surface {
        return standard_surface(in);
    }";
    for (what, alpha, shader) in [("cut", "Mask(0.5)", cut), ("moved", "Opaque", moved)] {
        let root = fanalor_testkit::scratch_root();
        let paint = |name: &str, side: u32, grey: u8| {
            let png = fanalor_testkit::png_bytes(side, side, [grey, grey, grey, 255]);
            std::fs::write(root.join(name), png).expect("written");
        };
        let name = |at: &str| {
            let material = format!(
                "(version: 1, domain: Surface, shader: \"leaves.wgsl\", \
                 standard: (alpha: {alpha}), \
                 textures: {{\"leaves\": Layers(Data, [\"first.png\", \"{at}\"])}})"
            );
            std::fs::write(root.join("leaves.material.ron"), material).expect("written");
        };
        std::fs::write(root.join("leaves.wgsl"), shader).expect("written");
        paint("first.png", 4, 0);
        paint("second.png", 4, 0);
        paint("third.png", 4, 255);
        name("second.png");
        let path = |raw: &str| AssetPath::new(raw).expect("a path");
        let start = || {
            let mut session = empty(root.path());
            let world = session.world_mut();
            cube(world, Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
            let sheet = cube(world, Vec3::new(0.0, 2.0, 0.0), Vec3::new(2.0, 0.1, 2.0));
            mesh(world, sheet).material = Some(path("leaves.material.ron"));
            spot(world, (Vec3::new(0.0, 4.0, 0.0), Vec3::ZERO), 40.0, 8.0);
            camera(world, (Vec3::new(0.0, 3.0, 6.0), Vec3::ZERO), 60.0);
            session
        };
        let mut session = start();
        let Some(first) = shoot(&mut session, "tiles-layers") else {
            return;
        };
        shoot(&mut session, "tiles-layers").expect("drawn");
        assert_eq!(session.lamp_tiles_drawn(), 1, "{what}: still");
        let mut check = |changed: &str, drawn: u64, like_the_first: bool| {
            session.reload(&path(changed));
            session.step(1, 1.0 / 60.0);
            let now = shoot(&mut session, "tiles-layers").expect("drawn");
            assert_eq!(session.lamp_tiles_drawn(), drawn, "{what}: {changed}");
            let there = shoot(&mut start(), "tiles-layers-anew").expect("drawn");
            // One level apart where its tile is in another cell, as above.
            assert!(furthest(&now, &there).0 <= 1, "{what}: {changed}");
            let same = furthest(&now, &first).0 < 20;
            assert_eq!(same, like_the_first, "{what}: {changed}");
        };
        // The layer it reads, alone.
        paint("second.png", 4, 255);
        check("second.png", 2, false);
        // The first, whose new size makes them all again.
        paint("first.png", 8, 0);
        check("first.png", 3, false);
        paint("second.png", 8, 0);
        check("second.png", 4, true);
        // Another file in its place.
        name("third.png");
        check("leaves.material.ron", 5, false);
        shoot(&mut session, "tiles-layers").expect("drawn");
        assert_eq!(session.lamp_tiles_drawn(), 5, "{what}: still again");
    }
}

#[test]
fn particles_under_a_light_cast_nothing_and_draw_no_tile() {
    let Some((mut session, hall)) = open("tiles-no-particles") else {
        return;
    };
    // Under the second spot, large, dark and between it and the floor.
    let world = session.world_mut();
    let at = world
        .get::<Transform3D>(hall.spots[1])
        .expect("placed")
        .translation;
    let emitter = place(world, Transform3D::from_translation(at - Vec3::Y * 2.0));
    world.insert(
        emitter,
        ParticleEmitter3D {
            rate: 200.0,
            lifetime: (1.0, 1.0),
            ..ParticleEmitter3D::default()
        },
    );
    for _ in 0..5 {
        session.step(3, 1.0 / 60.0);
        shoot(&mut session, "tiles-particles").expect("drawn");
    }
    let world = session.world_mut();
    let alive = world.get::<ParticleEmitter3D>(emitter).expect("lit");
    assert!(alive.alive() > 10, "there are some");
    assert_eq!(session.lamp_tiles_drawn(), 16, "moving as they do");
}

#[test]
fn two_cameras_of_one_world_share_its_tiles() {
    let Some((mut session, _)) = open("tiles-one-camera") else {
        return;
    };
    // A split view: each half its own camera, both seeing every light.
    let world = session.world_mut();
    let second = camera(world, (Vec3::new(3.0, 15.0, 25.0), Vec3::ZERO), 60.0);
    for (entity, camera) in world.query_mut::<Camera3D>() {
        camera.viewport.width = 0.5;
        camera.viewport.x = if entity == second { 0.5 } else { 0.0 };
    }
    shoot(&mut session, "tiles-two-cameras").expect("drawn");
    shoot(&mut session, "tiles-two-cameras").expect("drawn");
    assert_eq!(session.lamp_tiles_drawn(), 16, "as one camera drew");
}

#[test]
fn a_lost_device_has_its_tiles_drawn_again() {
    let Some((mut session, _)) = open("tiles-device") else {
        return;
    };
    let healthy = shoot(&mut session, "tiles-device").expect("drawn");
    let gpu = session.gpu().expect("a screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost)
    );
    let again = shoot(&mut session, "tiles-device-again").expect("drawn");
    assert_eq!(furthest(&healthy, &again).0, 0);
    assert_eq!(session.lamp_tiles_drawn(), 16, "the new device's");
}

#[test]
fn a_light_keeps_its_tiles_while_other_worlds_are_drawn_in_the_frame() {
    let root = fanalor_testkit::scratch_root();
    // Room for one of the two lights.
    std::fs::write(
        root.join("default.render.ron"),
        "(version: 1, lamp_shadow_tiles: 6)",
    )
    .expect("written");
    let boxes = ["scenes/shadows3d.ron", "scenes/shapes3d.ron"];
    for scene in boxes {
        fanalor_testkit::copy_workspace_asset(&root, scene);
    }
    let mut session = empty(root.path());
    let world = session.world_mut();
    cube(world, Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 20.0));
    for x in [-4.0, 4.0] {
        point(world, Vec3::new(x, 2.0, 0.0), 5.0);
        cube(world, Vec3::new(x, 0.5, 1.0), Vec3::splat(0.5));
    }
    let eye = camera(world, (Vec3::new(-0.3, 4.0, 12.0), Vec3::ZERO), 60.0);
    // Which box has a shadow before it: the left one's light's or the
    // right's. Not by the tiles drawn: a picture with a sun makes the map
    // again.
    let left_casts = |session: &Headless, shot: &fanalor_core::Screenshot| {
        let [left, right] =
            [-4.0, 4.0].map(|x| sum(shot, pixel_of(session.world(), Vec3::new(x, 0.0, 1.6))));
        assert!(left.max(right) > left.min(right) * 2, "{left} {right}");
        left < right
    };
    let Some(first) = shoot(&mut session, "tiles-kept") else {
        return;
    };
    assert!(left_casts(&session, &first), "the nearer");
    // The eye sways over the middle, and each frame of the editor draws
    // another world's picture first.
    for (i, x) in [0.3, -0.3].into_iter().enumerate() {
        let path = [AssetPath::new(boxes[i]).expect("a path")];
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while session.thumbnails(&path).drawn <= i as u64 {
            assert!(std::time::Instant::now() < limit, "no thumbnail");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let at = session.world_mut().get_mut::<Transform3D>(eye);
        at.expect("placed").translation.x = x;
        let shot = shoot(&mut session, "tiles-kept").expect("drawn");
        assert!(left_casts(&session, &shot), "it keeps them at {x}");
    }
}

#[test]
fn another_world_drawn_between_two_frames_leaves_no_shadow_of_its_own() {
    let root = fanalor_testkit::scratch_root();
    fanalor_testkit::copy_workspace_asset(&root, "scenes/lamps3d.ron");
    let mut session = empty(root.path());
    hall(session.world_mut());
    let Some(alone) = shoot(&mut session, "tiles-alone") else {
        return;
    };
    // A scene's thumbnail: its own world, lights and casters, through the
    // same map, its seven tiles over seven of the hall's sixteen.
    let sample = [AssetPath::new("scenes/lamps3d.ron").expect("a path")];
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while session.thumbnails(&sample).shown < 1 {
        assert!(std::time::Instant::now() < limit, "no thumbnail");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(session.lamp_tiles_drawn(), 16 + 7);
    let after = shoot(&mut session, "tiles-after").expect("drawn");
    assert_eq!(furthest(&alone, &after).0, 0);
    let drawn = session.lamp_tiles_drawn();
    assert!(drawn > 16 + 7, "those it drew over are drawn again");
    shoot(&mut session, "tiles-after").expect("drawn");
    assert_eq!(session.lamp_tiles_drawn(), drawn, "and then kept");
}
