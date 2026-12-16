//! The sections of how an entity takes part in the 3D simulation: its body,
//! its collider — and which body's compound that is, if any — what it
//! collides with, the character it may be and the joint it may carry.

use fanalor_core::egui::{RichText, Ui};
use fanalor_core::UiFrame;
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::colliders::owner;
use fanalor_scene::{Collider2D, Collider3D, CollisionLayers, Name, Pickable, RigidBody3D, Sensor};

use super::super::collision::{self, Offer};
use super::super::{character3d, collider3d, joint3d, mixed, rigid_body3d};
use super::gate;
use crate::multi_edit::MultiEdit;

/// The 3D body and collider sections `entity` has; what to call the edit
/// one of them is in the middle of, if any.
pub(super) fn show(
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    entity: Entity,
    multi: &mut MultiEdit,
) -> Option<&'static str> {
    let mut claim = None;
    if let Some(body) = gate(
        frame.world.get_mut::<RigidBody3D>(entity),
        multi,
        RigidBody3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[RigidBody3D::NAME]);
        claim = claim.or(rigid_body3d::show(ui, body));
    }
    // The body whose compound the collider joins — its own, or the nearest
    // above it — is read for the collider's problem line: a mesh on a
    // dynamic body is refused, and says so under the shape.
    let owner = owner::of(frame.world, entity);
    let body = owner.and_then(|owner| frame.world.get::<RigidBody3D>(owner).copied());
    let joins = part_of(frame.world, entity, owner);
    if let Some(collider) = gate(
        frame.world.get_mut::<Collider3D>(entity),
        multi,
        Collider3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[Collider3D::NAME]);
        claim = claim.or(collider3d::show(ui, collider, body.as_ref()));
        ui.label(RichText::new(joins).small().weak());
    }
    // Layers on a collider, or on a body for its whole compound; the
    // sensor mark on a collider; the pickable mark on either. A 2D
    // collider on the same entity has the layers' widget already, and a
    // character none: either is offered the pickable mark alone.
    match collision_group(frame.world, entity, owner) {
        Group::Whole => {
            let filter = [CollisionLayers::NAME, Sensor::NAME, Pickable::NAME];
            if multi.editable(&filter) {
                ui.separator();
                mixed::marker(ui, multi, &filter);
                let offer = Offer {
                    sensor: frame.world.get::<Collider3D>(entity).is_some(),
                    one_way: false,
                    pickable: true,
                };
                claim = claim.or(collision::show(ui, frame.world, entity, offer));
            }
        }
        Group::PickableAlone => {
            if multi.editable(&[Pickable::NAME]) {
                ui.separator();
                mixed::marker(ui, multi, &[Pickable::NAME]);
                claim = claim.or(collision::pickable(ui, frame.world, entity));
            }
        }
        Group::None => {}
    }
    let character = [fanalor_scene::CharacterBody3D::NAME];
    if multi.editable(&character) {
        mixed::marker(ui, multi, &character);
        claim = claim.or(character3d::show(ui, frame.world, entity));
    }
    if frame.world.get::<fanalor_scene::Joint3D>(entity).is_some()
        && multi.editable(&[fanalor_scene::Joint3D::NAME])
    {
        let ends = joint3d::ends(frame.world, entity);
        if let Some(joint) = frame.world.get_mut::<fanalor_scene::Joint3D>(entity) {
            ui.separator();
            mixed::marker(ui, multi, &[fanalor_scene::Joint3D::NAME]);
            claim = claim.or(joint3d::show(ui, joint, &ends));
        }
    }
    claim
}

/// What the collider is part of, in a line: its own body or character, one
/// above it (by name), or nothing — static where the hierarchy puts it.
fn part_of(world: &World, entity: Entity, owner: Option<Entity>) -> String {
    let Some(owner) = owner else {
        return "static: no body on it or above it".to_owned();
    };
    let character = world.get::<fanalor_scene::CharacterBody3D>(owner).is_some();
    if owner == entity {
        return if character {
            "this character's own: what move_and_slide casts".to_owned()
        } else {
            "part of this body's compound".to_owned()
        };
    }
    let name = world
        .get::<Name>(owner)
        .map_or_else(|| format!("{owner:?}"), |name| name.as_str().to_owned());
    if character {
        format!("part of {name}, a character: never in its own way")
    } else {
        format!("part of {name}'s compound")
    }
}

/// What of the 3D collision group an entity is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    /// The layers, the sensor mark on a collider, and the pickable mark.
    Whole,
    /// The pickable mark alone: a character, which has no layers of its
    /// own here, or an entity whose 2D collider has the layers' widget.
    PickableAlone,
    /// None: nothing a ray can meet.
    None,
}

/// The group `entity` is offered, `owner` the body its collider joins.
fn collision_group(world: &World, entity: Entity, owner: Option<Entity>) -> Group {
    let collider = world.get::<Collider3D>(entity).is_some();
    let rigid = world.get::<RigidBody3D>(entity).is_some();
    if (collider || rigid) && world.get::<Collider2D>(entity).is_none() {
        Group::Whole
    } else if collider || owner == Some(entity) {
        Group::PickableAlone
    } else {
        Group::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec3;
    use fanalor_scene::CharacterBody3D;

    fn group(world: &World, entity: Entity) -> Group {
        collision_group(world, entity, owner::of(world, entity))
    }

    #[test]
    fn a_character_and_an_entity_of_both_dimensions_are_offered_the_mark_alone() {
        let mut world = World::new();
        let character = world.spawn();
        world.insert(character, CharacterBody3D::default());
        assert_eq!(group(&world, character), Group::PickableAlone);
        let both = world.spawn();
        world.insert(both, Collider3D::cuboid(Vec3::ONE));
        world.insert(both, Collider2D::Circle { radius: 1.0 });
        assert_eq!(group(&world, both), Group::PickableAlone);
        let body = world.spawn();
        world.insert(body, RigidBody3D::new_kinematic());
        assert_eq!(group(&world, body), Group::Whole);
        let collider = world.spawn();
        world.insert(collider, Collider3D::cuboid(Vec3::ONE));
        assert_eq!(group(&world, collider), Group::Whole);
        let flat = world.spawn();
        world.insert(flat, Collider2D::Circle { radius: 1.0 });
        assert_eq!(group(&world, flat), Group::None);
    }
}
