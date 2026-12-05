//! Whichever 3D light an entity has: what the `Light3D*` properties read
//! and write, so one track flickers a sun, a bulb or a torch alike.

use fanalor_ecs::{Entity, World};

use crate::{DirectionalLight3D, PointLight3D, SpotLight3D};

/// Its light's colour: the directional light's, else the point light's,
/// else the spot light's — the first an entity carrying two has.
pub(super) fn color(world: &World, entity: Entity) -> Option<[f32; 3]> {
    world
        .get::<DirectionalLight3D>(entity)
        .map(|l| l.color)
        .or_else(|| world.get::<PointLight3D>(entity).map(|l| l.color))
        .or_else(|| world.get::<SpotLight3D>(entity).map(|l| l.color))
}

/// Its light's energy, of the light [`color`] reads.
pub(super) fn energy(world: &World, entity: Entity) -> Option<f32> {
    world
        .get::<DirectionalLight3D>(entity)
        .map(|l| l.energy)
        .or_else(|| world.get::<PointLight3D>(entity).map(|l| l.energy))
        .or_else(|| world.get::<SpotLight3D>(entity).map(|l| l.energy))
}

/// Its point or spot light's range; a directional light has none.
pub(super) fn range(world: &World, entity: Entity) -> Option<f32> {
    world
        .get::<PointLight3D>(entity)
        .map(|l| l.range)
        .or_else(|| world.get::<SpotLight3D>(entity).map(|l| l.range))
}

/// Sets the colour of the light [`color`] reads; `None` without one.
pub(super) fn set_color(world: &mut World, entity: Entity, color: [f32; 3]) -> Option<()> {
    if let Some(l) = world.get_mut::<DirectionalLight3D>(entity) {
        l.color = color;
    } else if let Some(l) = world.get_mut::<PointLight3D>(entity) {
        l.color = color;
    } else {
        world.get_mut::<SpotLight3D>(entity)?.color = color;
    }
    Some(())
}

/// Sets the energy of the light [`energy`] reads; `None` without one.
pub(super) fn set_energy(world: &mut World, entity: Entity, energy: f32) -> Option<()> {
    if let Some(l) = world.get_mut::<DirectionalLight3D>(entity) {
        l.energy = energy;
    } else if let Some(l) = world.get_mut::<PointLight3D>(entity) {
        l.energy = energy;
    } else {
        world.get_mut::<SpotLight3D>(entity)?.energy = energy;
    }
    Some(())
}

/// Sets the range of the point or spot light [`range`] reads; `None`
/// without one.
pub(super) fn set_range(world: &mut World, entity: Entity, range: f32) -> Option<()> {
    if let Some(l) = world.get_mut::<PointLight3D>(entity) {
        l.range = range;
    } else {
        world.get_mut::<SpotLight3D>(entity)?.range = range;
    }
    Some(())
}
