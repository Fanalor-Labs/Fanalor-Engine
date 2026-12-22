use super::*;
use crate::Transform2D;
use fanalor_render::glam::Vec2;

#[derive(Debug, PartialEq, Serialize, serde::Deserialize)]
struct Health(u32);

#[test]
fn transform_is_replicated_and_interpolated_by_default() {
    let registry = ComponentRegistry::with_defaults();
    let replicated = registry.replicated();
    let transform = replicated
        .iter()
        .find(|c| c.name == "Transform2D")
        .expect("Transform replicates");
    assert!(transform.interpolated);
    let transform3d = replicated
        .iter()
        .find(|c| c.name == crate::Transform3D::NAME)
        .expect("Transform3D replicates");
    assert!(transform3d.interpolated);
}

#[test]
fn a_3d_transform_round_trips_and_slerps_on_the_wire() {
    use fanalor_render::glam::{Quat, Vec3};
    let registry = ComponentRegistry::with_defaults();
    let transform = *registry
        .replicated()
        .iter()
        .find(|c| c.name == crate::Transform3D::NAME)
        .expect("replicated");
    let mut world = World::new();
    let a = world.spawn();
    let at = crate::Transform3D::from_translation(Vec3::new(2.0, 4.0, -6.0))
        .with_rotation(Quat::from_rotation_y(1.0));
    world.insert(a, at);
    let bytes = registry
        .encode_replicated(transform, &world, a)
        .expect("has one")
        .expect("encodes");
    assert_eq!(bytes.len(), 23, "its wire form, not ten floats (40)");
    let b = world.spawn();
    registry
        .apply_replicated(transform, &mut world, b, &bytes)
        .expect("decodes");
    let read = *world.get::<crate::Transform3D>(b).expect("applied");
    assert_eq!(read.translation, at.translation, "bit for bit");
    assert_eq!(read.scale, at.scale, "bit for bit");
    let off = fanalor_testkit::rotation_apart(read.rotation, at.rotation);
    assert!(off < 1.5e-4, "the smallest three: {off} rad off");

    let zero = postcard::to_allocvec(&crate::Transform3DWire::from(&crate::Transform3D::default()))
        .expect("encodes");
    let half = registry
        .lerp_replicated(transform, &zero, &bytes, 0.5)
        .expect("interpolated")
        .expect("lerps");
    let half: crate::Transform3DWire = decode(&half).expect("decodes");
    let half = crate::Transform3D::from(half);
    assert_eq!(half.translation, Vec3::new(1.0, 2.0, -3.0));
    let off = fanalor_testkit::rotation_apart(half.rotation, Quat::from_rotation_y(0.5));
    assert!(
        off < 3e-4,
        "half of 1 rad about Y, rounded twice: {off} rad off"
    );

    // Drawn straight onto the entity, rounded once.
    let c = world.spawn();
    registry
        .apply_lerped_replicated(transform, &mut world, c, &zero, &bytes, 0.5)
        .expect("interpolated")
        .expect("applies");
    let drawn = *world.get::<crate::Transform3D>(c).expect("applied");
    assert_eq!(drawn.translation, Vec3::new(1.0, 2.0, -3.0));
    let off = fanalor_testkit::rotation_apart(drawn.rotation, Quat::from_rotation_y(0.5));
    assert!(off < 1.5e-4, "rounded once: {off} rad off");
}

#[test]
fn a_value_round_trips_and_interpolates() {
    let registry = ComponentRegistry::with_defaults();
    let transform = registry.replicated()[0];
    let mut world = World::new();
    let a = world.spawn();
    world.insert(a, Transform2D::from_translation(Vec2::new(2.0, 4.0)));

    let bytes = registry
        .encode_replicated(transform, &world, a)
        .expect("has one")
        .expect("encodes");
    assert_eq!(bytes.len(), 20, "five floats, nothing else");
    let b = world.spawn();
    registry
        .apply_replicated(transform, &mut world, b, &bytes)
        .expect("decodes");
    assert_eq!(world.get::<Transform2D>(b), world.get::<Transform2D>(a));

    let zero = postcard::to_allocvec(&Transform2D::default()).expect("encodes");
    let half = registry
        .lerp_replicated(transform, &zero, &bytes, 0.5)
        .expect("interpolated")
        .expect("lerps");
    let half: Transform2D = decode(&half).expect("decodes");
    assert_eq!(half.translation, Vec2::new(1.0, 2.0));
}

#[test]
fn a_type_must_be_registered_before_it_replicates() {
    let mut registry = ComponentRegistry::new();
    assert!(matches!(
        registry.replicate::<Health>(),
        Err(ReplicateError::NotRegistered(_))
    ));
    registry.register::<Health>("Health");
    registry.replicate::<Health>().expect("registered now");
    let health = registry.replicated()[0];
    assert_eq!(health.name, "Health");
    assert!(!health.interpolated);
    assert!(registry.lerp_replicated(health, &[1], &[2], 0.5).is_none());
}

#[test]
fn junk_and_trailing_bytes_change_nothing() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Health>("Health").replicated();
    let health = registry.replicated()[0];
    let mut world = World::new();
    let e = world.spawn();
    for junk in [
        &[][..],
        &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF][..],
        &[3, 0][..],
    ] {
        assert!(registry
            .apply_replicated(health, &mut world, e, junk)
            .is_err());
    }
    assert!(world.get::<Health>(e).is_none());
}

#[test]
fn a_type_no_entity_has_is_not_present() {
    let registry = ComponentRegistry::with_defaults();
    let transform3d = *registry
        .replicated()
        .iter()
        .find(|c| c.name == crate::Transform3D::NAME)
        .expect("replicated");
    let mut world = World::new();
    let flat = world.spawn();
    world.insert(flat, Transform2D::default());
    assert!(!registry.any_replicated(transform3d, &world));
    assert!(registry.any_replicated(registry.replicated()[0], &world));
    let deep = world.spawn();
    world.insert(deep, crate::Transform3D::default());
    assert!(registry.any_replicated(transform3d, &world));
}

/// A game's own wire form: a health of up to 255 sent as one byte.
#[derive(Debug, PartialEq, Serialize, serde::Deserialize)]
struct HealthByte(u8);

impl From<&Health> for HealthByte {
    fn from(health: &Health) -> Self {
        Self(health.0.min(255) as u8)
    }
}

impl From<HealthByte> for Health {
    fn from(byte: HealthByte) -> Self {
        Self(u32::from(byte.0))
    }
}

#[test]
fn a_type_replicated_as_its_wire_form_travels_as_it() {
    let mut registry = ComponentRegistry::new();
    registry.register::<Health>("Health");
    registry
        .replicate_as::<Health, HealthByte>()
        .expect("registered");
    let health = registry.replicated()[0];
    assert!(!health.interpolated);
    let mut world = World::new();
    let a = world.spawn();
    world.insert(a, Health(200));
    let bytes = registry
        .encode_replicated(health, &world, a)
        .expect("has one")
        .expect("encodes");
    assert_eq!(bytes, vec![200], "one byte, not a varint of a u32");
    let b = world.spawn();
    registry
        .apply_replicated(health, &mut world, b, &bytes)
        .expect("decodes");
    assert_eq!(world.get::<Health>(b), Some(&Health(200)));
    // Two bytes are not a `HealthByte`: nothing changes.
    assert!(registry
        .apply_replicated(health, &mut world, b, &[1, 2])
        .is_err());
    assert_eq!(world.get::<Health>(b), Some(&Health(200)));
    assert!(registry
        .apply_lerped_replicated(health, &mut world, b, &[1], &[2], 0.5)
        .is_none());
}

#[test]
fn a_handle_of_another_registry_removes_nothing() {
    let registry = ComponentRegistry::with_defaults();
    let transform = registry
        .replicated()
        .into_iter()
        .find(|c| c.name == Transform2D::NAME)
        .expect("replicated");
    // A registry built since — a game's library rebuilt — holding another
    // component at the handle's index.
    let stale = ReplicatedComponent {
        name: "SomethingRenamed",
        ..transform
    };
    let mut world = World::new();
    let entity = world.spawn();
    world.insert(entity, Transform2D::default());

    registry.remove_replicated(stale, &mut world, entity);
    assert!(world.get::<Transform2D>(entity).is_some(), "not its entry");

    registry.remove_replicated(transform, &mut world, entity);
    assert!(world.get::<Transform2D>(entity).is_none(), "its own handle");
}
