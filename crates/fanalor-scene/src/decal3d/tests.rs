use fanalor_ecs::World;

use super::*;

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("valid")
}

#[test]
fn a_default_decal_writes_nothing_and_a_full_one_reads_back() {
    let plain = Decal3D::default();
    assert_eq!(ron::to_string(&plain).expect("written"), "()");
    assert_eq!(ron::from_str::<Decal3D>("()").expect("read"), plain);
    let mut full = Decal3D {
        mark: DecalMark3D::Picture(path("marks/foot.png")),
        size: Vec3::new(0.3, 0.5, 0.6),
        color: [0.2, 0.1, 0.0],
        opacity: 0.5,
        emission: 2.0,
        normal_fade: 0.25,
        layers: 0b10,
        order: -3,
        lifetime: Some(8.0),
        fade_out: 2.0,
        ..Decal3D::default()
    };
    let text = ron::to_string(&full).expect("written");
    assert_eq!(ron::from_str::<Decal3D>(&text).expect("read"), full);
    // How old it is is not the file's.
    full.state.age = 3.0;
    assert_eq!(ron::to_string(&full).expect("written"), text);
    let ring: Decal3D = ron::from_str("(mark: Ring(width: 0.2))").expect("read");
    assert_eq!(ring.mark, DecalMark3D::Ring { width: 0.2 });
}

#[test]
fn it_fades_at_the_end_of_its_life_and_ends() {
    let mut world = World::new();
    let spawn = |world: &mut World, lifetime, fade_out| {
        let entity = world.spawn();
        let decal = Decal3D {
            opacity: 0.8,
            lifetime,
            fade_out,
            ..Decal3D::default()
        };
        world.insert(entity, decal);
        entity
    };
    let kept = spawn(&mut world, None, 1.0);
    let fading = spawn(&mut world, Some(4.0), 2.0);
    let cut = spawn(&mut world, Some(3.0), 0.0);
    let broken = spawn(&mut world, Some(f32::NAN), 1.0);
    let opacity = |world: &World, e| world.get::<Decal3D>(e).expect("there").opacity_now();
    assert!(advance(&mut world, 1.0).is_empty());
    assert_eq!(opacity(&world, fading), 0.8);
    assert!(advance(&mut world, 1.5).is_empty());
    assert!((opacity(&world, fading) - 0.6).abs() < 1.0e-6);
    assert_eq!(opacity(&world, cut), 0.8);
    assert_eq!(advance(&mut world, 0.5), [cut]);
    assert!(advance(&mut world, 0.0).is_empty(), "no time passed");
    world.despawn(cut);
    assert_eq!(advance(&mut world, 1.0), [fading]);
    assert_eq!(opacity(&world, fading), 0.0);
    assert_eq!(opacity(&world, kept), 0.8);
    // What `problem` says of it: it never ends, and is there.
    assert!(!world.get::<Decal3D>(broken).expect("there").is_finished());
    assert_eq!(opacity(&world, broken), 0.8);
    for (lifetime, fade_out) in [
        (f32::INFINITY, 1.0),
        (f32::INFINITY, f32::INFINITY),
        (4.0, f32::INFINITY),
        (4.0, f32::NAN),
        (4.0, -1.0),
    ] {
        let odd = spawn(&mut world, Some(lifetime), fade_out);
        advance(&mut world, 1.0);
        assert_eq!(opacity(&world, odd), 0.8, "{lifetime} {fade_out}");
    }
}

#[test]
fn the_oldest_left_makes_room_and_never_one_placed() {
    let mut world = World::new();
    let placed = world.spawn();
    world.insert(placed, Decal3D::default());
    let at = Transform3D::from_translation(Vec3::X);
    let left = |world: &mut World, limit| leave(world, Decal3D::disc(1.0), at, limit);
    let first = left(&mut world, 2).expect("left");
    assert_eq!(world.get::<Transform3D>(first), Some(&at));
    let second = left(&mut world, 2).expect("left");
    let third = left(&mut world, 2).expect("left");
    assert!(!world.is_alive(first) && world.is_alive(second) && world.is_alive(placed));
    // One taken away by the game itself leaves the order of the rest.
    world.despawn(second);
    let fourth = left(&mut world, 2).expect("left");
    assert!(world.is_alive(third));
    let order = |e| world.get::<Decal3D>(e).expect("there").laid_by();
    assert!(order(placed) < order(third) && order(third) < order(fourth));
    // A lower limit: as many go as are over it.
    let fifth = left(&mut world, 1).expect("left");
    assert!(!world.is_alive(third) && !world.is_alive(fourth) && world.is_alive(fifth));
    assert!(left(&mut world, 0).is_none(), "none is left");
    assert!(!world.is_alive(fifth) && world.is_alive(placed));
}

#[test]
fn it_lies_on_a_surface_with_its_top_where_it_is_told() {
    let point = Vec3::new(1.0, 2.0, 3.0);
    for (normal, toward) in [
        (Vec3::Y, Vec3::X),
        (Vec3::new(0.3, 2.0, -0.5), Vec3::new(1.0, 1.0, 1.0)),
        (Vec3::NEG_Y, Vec3::Z),
        (Vec3::X, Vec3::Y),
    ] {
        let at = Decal3D::lying(point, normal, toward);
        assert_eq!(at.translation, point);
        assert!((at.rotation * Vec3::Y - normal.normalize()).length() < 1.0e-5);
        let top = at.rotation * Vec3::NEG_Z;
        assert!(top.dot(toward) > 0.0, "{normal} {toward}: {top}");
        let off = top.dot(toward.cross(normal)) / (toward.length() * normal.length());
        assert!(off.abs() < 1.0e-5, "{normal} {toward}: {top}");
    }
    // No way to tell: still on the surface.
    for (normal, toward) in [
        (Vec3::Y, Vec3::Y),
        (Vec3::Z, Vec3::ZERO),
        (Vec3::ZERO, Vec3::X),
    ] {
        let at = Decal3D::lying(point, normal, toward);
        assert!(at.rotation.is_normalized(), "{normal} {toward}");
        let up = normal.try_normalize().unwrap_or(Vec3::Y);
        assert!((at.rotation * Vec3::Y - up).length() < 1.0e-5);
    }
}

#[test]
fn what_it_cannot_draw_with_is_said() {
    assert_eq!(Decal3D::ring(2.0, 0.2).problem(), None);
    assert_eq!(Decal3D::ring(2.0, 0.2).size, Vec3::new(4.0, 2.0, 4.0));
    let broken: [fn(&mut Decal3D); 7] = [
        |d| d.size.x = f32::NAN,
        |d| d.size.y = 0.0,
        |d| d.color[1] = -1.0,
        |d| d.opacity = f32::INFINITY,
        |d| d.mark = DecalMark3D::Ring { width: f32::NAN },
        |d| d.lifetime = Some(f32::NAN),
        |d| d.fade_out = f32::NAN,
    ];
    for (at, breaks) in broken.iter().enumerate() {
        let mut decal = Decal3D::default();
        breaks(&mut decal);
        assert!(decal.problem().is_some(), "{at}");
    }
}
