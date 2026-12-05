use super::*;
use crate::hierarchy;

fn spawn(world: &mut World, transform: Transform2D, caster: ShadowCaster2D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, transform);
    world.insert(entity, caster);
    entity
}

#[test]
fn a_box_collider_casts_its_four_corners() {
    let mut world = World::new();
    let wall = spawn(
        &mut world,
        Transform2D::from_translation(Vec2::new(2.0, 0.0)),
        ShadowCaster2D::default(),
    );
    world.insert(
        wall,
        Collider2D::Box {
            half_extents: Vec2::new(0.5, 1.0),
        },
    );
    let found = occluders(&world, &WorldTransforms2D::from_world(&world), None);
    assert_eq!(found.len(), 1);
    assert!(found[0].closed && !found[0].self_shadow);
    assert!(found[0].points.contains(&Vec2::new(2.5, 1.0)));
    assert!(found[0].points.contains(&Vec2::new(1.5, -1.0)));
}

#[test]
fn a_circle_collider_casts_a_polygon_around_it() {
    let mut world = World::new();
    let ball = spawn(
        &mut world,
        Transform2D::from_translation(Vec2::new(0.0, 3.0)),
        ShadowCaster2D {
            self_shadow: true,
            ..ShadowCaster2D::default()
        },
    );
    world.insert(ball, Collider2D::Circle { radius: 2.0 });
    let found = occluders(&world, &WorldTransforms2D::from_world(&world), None);
    assert_eq!(found[0].points.len(), CIRCLE_SIDES);
    assert!(found[0].self_shadow);
    assert!(found[0]
        .points
        .iter()
        .all(|p| (p.distance(Vec2::new(0.0, 3.0)) - 2.0).abs() < 1e-4));
}

#[test]
fn a_collider_shape_without_a_collider_casts_nothing() {
    let mut world = World::new();
    spawn(
        &mut world,
        Transform2D::default(),
        ShadowCaster2D::default(),
    );
    let flat = spawn(
        &mut world,
        Transform2D::default(),
        ShadowCaster2D::default(),
    );
    world.insert(
        flat,
        Collider2D::Box {
            half_extents: Vec2::new(0.0, 1.0),
        },
    );
    assert!(occluders(&world, &WorldTransforms2D::from_world(&world), None).is_empty());
}

#[test]
fn a_polygon_follows_its_parent() {
    let mut world = World::new();
    let parent = world.spawn();
    world.insert(
        parent,
        Transform2D::from_translation(Vec2::new(10.0, 0.0)).with_scale(Vec2::splat(2.0)),
    );
    world.insert(parent, crate::SceneId::new());
    let line = spawn(
        &mut world,
        Transform2D::default(),
        ShadowCaster2D {
            shape: CasterShape::Polygon {
                points: vec![Vec2::ZERO, Vec2::new(1.0, 0.0)],
                closed: false,
            },
            self_shadow: false,
            ..ShadowCaster2D::default()
        },
    );
    hierarchy::set_parent(&mut world, line, parent).expect("no cycle");
    let found = occluders(&world, &WorldTransforms2D::from_world(&world), None);
    assert!(!found[0].closed);
    assert_eq!(
        found[0].points,
        [Vec2::new(10.0, 0.0), Vec2::new(12.0, 0.0)]
    );
}

#[test]
fn a_solid_layer_casts_its_generated_boxes() {
    let mut world = World::new();
    let layer = spawn(
        &mut world,
        Transform2D::default(),
        ShadowCaster2D::default(),
    );
    let mut map = Tilemap::default();
    map.collision = true;
    map.set(
        fanalor_render::glam::IVec2::new(0, 0),
        Some(crate::Tile::default()),
    );
    map.set(
        fanalor_render::glam::IVec2::new(3, 0),
        Some(crate::Tile::default()),
    );
    world.insert(layer, map);
    crate::tilemap::sync_colliders(&mut world);
    // Another layer's boxes are not this caster's.
    let other = world.spawn();
    world.insert(other, Transform2D::default());
    let mut other_map = Tilemap::default();
    other_map.collision = true;
    other_map.set(
        fanalor_render::glam::IVec2::new(9, 9),
        Some(crate::Tile::default()),
    );
    world.insert(other, other_map);
    crate::tilemap::sync_colliders(&mut world);

    let found = occluders(&world, &WorldTransforms2D::from_world(&world), None);
    assert_eq!(found.len(), 2, "two separate tiles, two boxes: {found:?}");
    assert!(found.iter().all(|o| o.closed && o.points.len() == 4));
}

#[test]
fn one_caster_s_outlines_are_its_own() {
    let mut world = World::new();
    let mine = spawn(
        &mut world,
        Transform2D::default(),
        ShadowCaster2D::default(),
    );
    world.insert(mine, Collider2D::Circle { radius: 1.0 });
    let theirs = spawn(
        &mut world,
        Transform2D::default(),
        ShadowCaster2D::default(),
    );
    world.insert(theirs, Collider2D::Circle { radius: 1.0 });
    let plain = world.spawn();
    world.insert(plain, Transform2D::default());
    world.insert(plain, Collider2D::Circle { radius: 1.0 });
    assert_eq!(outlines_of(&world, mine, None).len(), 1);
    assert!(
        outlines_of(&world, plain, None).is_empty(),
        "no caster, no shadow"
    );
    assert_eq!(
        occluders(&world, &WorldTransforms2D::from_world(&world), None).len(),
        2
    );
}
