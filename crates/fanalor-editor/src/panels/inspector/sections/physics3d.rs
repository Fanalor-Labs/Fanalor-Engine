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
    // sensor mark on a collider; the pickable mark on either. A 2D collider on the same entity has the
    // widget already.
    let has_collider = frame.world.get::<Collider3D>(entity).is_some();
    let has_body = frame.world.get::<RigidBody3D>(entity).is_some();
    let filter = [CollisionLayers::NAME, Sensor::NAME, Pickable::NAME];
    if (has_collider || has_body)
        && frame.world.get::<Collider2D>(entity).is_none()
        && multi.editable(&filter)
    {
        ui.separator();
        mixed::marker(ui, multi, &filter);
        let offer = Offer {
            sensor: has_collider,
            one_way: false,
            pickable: true,
        };
        claim = claim.or(collision::show(ui, frame.world, entity, offer));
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
