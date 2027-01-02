//! Point and spot lights' shadows through the engine's own frame,
//! headless: a box before a wall is dark on it under a spot light and
//! under each of a point light's six faces, a plain wall shows no seam
//! where a point light's tiles meet, and a world whose lamps cast nothing
//! makes no layer for them. Each picture is compared with the same frame
//! with the shadows off. Skips without a GPU adapter, unless
//! `FANALOR_REQUIRE_GPU=1`.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod lamps;

use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{DirectionalLight3D, MeshInstance3D, PointLight3D, Shadows3D, Transform3D};
use lamps::*;

/// A box 2 m from the origin along `toward` before a wall at 4 m, seen from
/// beside the origin.
fn box_before_a_wall(toward: Vec3) -> fanalor_core::Headless {
    let mut session = empty(fanalor_testkit::scratch_root().path());
    let world = session.world_mut();
    wall(world, toward, 4.0);
    let small = cube(world, toward * 2.0, Vec3::splat(0.5));
    world
        .get_mut::<Transform3D>(small)
        .expect("placed")
        .rotation = Quat::from_rotation_arc(Vec3::Z, -toward);
    let aside = toward.any_orthonormal_vector();
    let over = toward.cross(aside);
    camera(world, (aside * 1.5 + over, toward * 4.0), 60.0);
    session
}

/// Its shadow's middle is dark and beside it as lit as with no shadow.
fn shadows_the_wall(session: &mut fanalor_core::Headless, toward: Vec3, name: &str) -> bool {
    let Some(on) = shoot(session, name) else {
        return false;
    };
    cast(session.world_mut(), false);
    let off = shoot(session, &format!("{name}-off")).expect("the adapter is there");
    let world = session.world();
    let aside = toward.any_orthonormal_vector();
    let over = toward.cross(aside);
    // The box's half is 0.25 at 2 m, its near face at 1.75: its shadow's
    // half at the wall is 0.25 / 1.75 * 4 = 0.57.
    for (x, y) in [(0.0, 0.0), (-0.4, 0.0), (0.4, -0.4), (0.0, 0.4)] {
        let at = pixel_of(world, toward * 4.0 + aside * x + over * y);
        let (dark, lit) = (sum(&on, at), sum(&off, at));
        assert!(
            dark * 3 < lit,
            "{name}: ({x}, {y}) in the shadow is {dark}, {lit} without one"
        );
    }
    for (x, y) in [(-0.8, 0.0), (0.8, 0.8), (0.0, 0.8), (1.2, 1.0)] {
        let at = pixel_of(world, toward * 4.0 + aside * x + over * y);
        let (seen, lit) = (sum(&on, at), sum(&off, at));
        assert!(
            (seen - lit).abs() <= 6 && lit > 150,
            "{name}: ({x}, {y}) in the open is {seen}, {lit} without shadows"
        );
    }
    true
}

#[test]
fn a_box_before_a_wall_is_dark_on_it_under_each_of_a_point_lights_faces() {
    for (toward, name) in [
        (Vec3::X, "right"),
        (Vec3::NEG_X, "left"),
        (Vec3::Y, "up"),
        (Vec3::NEG_Y, "down"),
        (Vec3::Z, "back"),
        (Vec3::NEG_Z, "front"),
    ] {
        let mut session = box_before_a_wall(toward);
        point(session.world_mut(), Vec3::ZERO, 12.0);
        if !shadows_the_wall(&mut session, toward, &format!("lamps-point-{name}")) {
            return;
        }
    }
}

#[test]
fn a_box_before_a_wall_is_dark_on_it_under_a_spot_light() {
    for (toward, angle, name) in [
        (Vec3::NEG_Z, 40.0, "front"),
        (Vec3::NEG_Y, 40.0, "down"),
        (Vec3::new(1.0, 1.0, -1.0).normalize(), 75.0, "aslant"),
    ] {
        let mut session = box_before_a_wall(toward);
        spot(session.world_mut(), (Vec3::ZERO, toward), angle, 12.0);
        if !shadows_the_wall(&mut session, toward, &format!("lamps-spot-{name}")) {
            return;
        }
    }
}

/// The picture with the lamps casting against the one without: how far
/// the furthest pixel is.
fn shading_of_nothing(session: &mut fanalor_core::Headless, name: &str) -> Option<u8> {
    let on = shoot(session, name)?;
    cast(session.world_mut(), false);
    let off = shoot(session, &format!("{name}-off"))?;
    cast(session.world_mut(), true);
    let (most, at) = furthest(&on, &off);
    eprintln!("{name}: {most} of 255 at {at:?}");
    Some(most)
}

#[test]
fn a_plain_wall_shows_no_seam_where_a_point_lights_tiles_meet() {
    // Square on: the picture holds the −Z face's four edges, at 45°.
    let mut session = empty(fanalor_testkit::scratch_root().path());
    let world = session.world_mut();
    wall(world, Vec3::NEG_Z, 3.0);
    let lamp = point(world, Vec3::ZERO, 20.0);
    camera(world, (Vec3::ZERO, Vec3::NEG_Z), 100.0);
    let Some(most) = shading_of_nothing(&mut session, "lamps-seam-square") else {
        return;
    };
    assert!(most <= 4, "{most} of 255");
    // The lamp near the wall and the wall grazed out to its range, and then
    // far from it.
    for (away, back) in [(0.4, 2.5), (10.0, 0.0)] {
        let world = session.world_mut();
        let at = Vec3::new(0.3, 0.2, away - 3.0);
        world.insert(lamp, Transform3D::from_translation(at));
        for (_, camera) in world.query_mut::<fanalor_scene::Camera3D>() {
            camera.priority -= 1;
        }
        camera(world, (Vec3::new(0.3, 0.2, back), Vec3::NEG_Z * 3.0), 100.0);
        let most = shading_of_nothing(&mut session, &format!("lamps-seam-{away}")).expect("drawn");
        assert!(most <= 4, "{most} of 255, {away} m off");
    }
    // A wall that faces two tiles at once, their edge down its middle, and
    // one three, a corner of the cube in it.
    for (toward, name) in [
        (Vec3::new(1.0, 0.0, -1.0), "edge"),
        (Vec3::new(1.0, 1.0, -1.0), "corner"),
    ] {
        let toward = toward.normalize();
        let mut session = empty(fanalor_testkit::scratch_root().path());
        let world = session.world_mut();
        wall(world, toward, 3.0);
        point(world, Vec3::ZERO, 20.0);
        camera(world, (Vec3::ZERO, toward), 100.0);
        let most = shading_of_nothing(&mut session, &format!("lamps-seam-{name}")).expect("drawn");
        assert!(most <= 4, "{most} of 255 on the {name}");
    }
}

#[test]
fn with_no_lamp_casting_no_layer_is_made_and_no_tile_drawn() {
    let mut session = box_before_a_wall(Vec3::NEG_Z);
    let lamp = point(session.world_mut(), Vec3::ZERO, 12.0);
    cast(session.world_mut(), false);
    let Some(before) = shoot(&mut session, "lamps-none") else {
        return;
    };
    assert_eq!(session.shadow_map_layers(), None, "no map at all");
    assert_eq!(session.lamp_tiles_drawn(), 0);
    // A sun's map is its cascades', as before...
    let world = session.world_mut();
    let sun = place(world, Transform3D::default());
    world.insert(
        sun,
        DirectionalLight3D {
            shadows: Some(Shadows3D::default()),
            ..DirectionalLight3D::default()
        },
    );
    shoot(&mut session, "lamps-none-sun").expect("drawn");
    assert_eq!(session.shadow_map_layers(), Some(3));
    // ...and a lamp that casts adds one.
    cast(session.world_mut(), true);
    shoot(&mut session, "lamps-and-sun").expect("drawn");
    assert_eq!(session.shadow_map_layers(), Some(4));
    assert_eq!(session.lamp_tiles_drawn(), 6);
    // Taken back, the picture is the first again, to the bit.
    session.world_mut().despawn(sun);
    cast(session.world_mut(), false);
    let after = shoot(&mut session, "lamps-none-again").expect("drawn");
    assert_eq!(furthest(&before, &after).0, 0);
    // A lamp whose shadow falls on nothing receiving changes nothing.
    cast(session.world_mut(), true);
    for (_, mesh) in session.world_mut().query_mut::<MeshInstance3D>() {
        mesh.receive_shadows = false;
    }
    let unread = shoot(&mut session, "lamps-unread").expect("drawn");
    assert_eq!(furthest(&before, &unread).0, 0);
    assert!(session.world().get::<PointLight3D>(lamp).is_some());
}

#[test]
fn a_box_told_not_to_cast_or_that_the_lamp_does_not_light_casts_nothing() {
    let toward = Vec3::NEG_Z;
    let mut session = box_before_a_wall(toward);
    let lamp = point(session.world_mut(), Vec3::ZERO, 12.0);
    let light = session.world_mut().get_mut::<PointLight3D>(lamp);
    light.expect("a lamp").layers = 0b1;
    let Some(casting) = shoot(&mut session, "lamps-told") else {
        return;
    };
    cast(session.world_mut(), false);
    let off = shoot(&mut session, "lamps-told-off").expect("drawn");
    cast(session.world_mut(), true);
    let middle = pixel_of(session.world(), toward * 4.0);
    assert!(sum(&casting, middle) * 3 < sum(&off, middle));
    let tell = |session: &mut fanalor_core::Headless, edit: fn(&mut MeshInstance3D)| {
        let world = session.world_mut();
        let small: Vec<_> = world
            .query::<Transform3D>()
            .filter(|(_, t)| t.scale == Vec3::splat(0.5))
            .map(|(e, _)| e)
            .collect();
        for entity in small {
            edit(world.get_mut::<MeshInstance3D>(entity).expect("a box"));
        }
        let shot = shoot(session, "lamps-told-not").expect("drawn");
        sum(&shot, middle)
    };
    let lit = sum(&off, middle);
    assert!((tell(&mut session, |m| m.cast_shadows = false) - lit).abs() <= 3);
    assert!(tell(&mut session, |m| m.cast_shadows = true) * 3 < lit);
    // On a layer the lamp does not light, it is not in its light to
    // darken anything.
    assert!((tell(&mut session, |m| m.light_layers = 0b10) - lit).abs() <= 3);
}

#[test]
fn the_lamps_sample_casts_by_its_torch_and_by_its_lamp() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = fanalor_core::App::default().with_asset_root(assets);
    let scene = fanalor_assets::AssetPath::new("scenes/lamps3d.ron").expect("valid");
    let mut session = fanalor_core::Headless::open(app, &scene).expect("the lamps sample loads");
    let Some(on) = shoot(&mut session, "lamps3d") else {
        return;
    };
    assert_eq!(session.lamp_tiles_drawn(), 7, "a point light and a spot");
    shoot(&mut session, "lamps3d").expect("drawn");
    assert_eq!(session.lamp_tiles_drawn(), 7, "once");
    cast(session.world_mut(), false);
    let off = shoot(&mut session, "lamps3d-off").expect("drawn");
    let at = |x: f32, z: f32| pixel_of(session.world(), Vec3::new(x, 0.0, z));
    // Behind the crate from the torch, and under the ball from the lamp.
    for (what, x, z) in [("crate", 1.9, 1.5), ("ball", 3.3, -0.2)] {
        let (dark, lit) = (sum(&on, at(x, z)), sum(&off, at(x, z)));
        assert!(dark + 30 < lit, "the {what}'s shadow: {dark}, {lit}");
    }
    // Beside the torch's own post, which casts none.
    for (x, z) in [(-1.4, 0.2), (-1.9, -0.6)] {
        let (seen, lit) = (sum(&on, at(x, z)), sum(&off, at(x, z)));
        assert!((seen - lit).abs() <= 3, "by the post: {seen}, {lit}");
    }
}
