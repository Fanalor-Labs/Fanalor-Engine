//! A skin's joint palette for this frame: one matrix per joint, taking a
//! vertex from the mesh's bind pose to where that joint has carried it, in
//! the mesh's own space.
//!
//! For joint `j`, `model⁻¹ · world(j) · inverse_bind(j)`: the joint's
//! world matrix undoes its bind and the mesh's own placement is taken back
//! out, because the instance's model matrix puts it back on the GPU — so
//! one instance path draws a skinned mesh and a rigid one. glTF ignores a
//! skinned node's own transform; with it taken out and put back, so does
//! this.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Mat4};
use fanalor_render::render3d::{JointPalette3D, SkinRefused, MAX_JOINTS};

use super::Skin3D;
use crate::hierarchy::parent_of;

/// The entity `skin`'s paths on `entity` start from: `root` parents up.
/// `None` when the hierarchy is not that deep.
pub fn skin_root(world: &World, entity: Entity, skin: &Skin3D) -> Option<Entity> {
    let mut at = entity;
    for _ in 0..skin.root {
        at = parent_of(world, at)?;
    }
    Some(at)
}

/// The palette of `skin` on the mesh drawn at `model`: its joints found by
/// `find` (a path from `root`) and placed in the world by `world_of` — the
/// draw's own matrices, so the mesh bends where its joints are drawn.
///
/// A joint `find` cannot name, or with no root, gets the identity — its
/// vertices held where the mesh is — and is handed to `missing` by path.
/// A model that cannot be undone leaves every joint at the identity. More
/// than [`MAX_JOINTS`] is refused. [`joint_palette_into`] poses into a
/// palette already made.
pub fn joint_palette(
    root: Option<Entity>,
    skin: &Skin3D,
    model: Affine3A,
    find: &mut dyn FnMut(Entity, &str) -> Option<Entity>,
    world_of: &dyn Fn(Entity) -> Affine3A,
    missing: &mut dyn FnMut(&str),
) -> Result<JointPalette3D, SkinRefused> {
    let mut palette = JointPalette3D::default();
    joint_palette_into(&mut palette, root, skin, model, find, world_of, missing)?;
    Ok(palette)
}

/// [`joint_palette`], posed into `palette` in the storage it already has:
/// what a draw list posing every skin every frame reuses. Refused, it is
/// left empty.
pub fn joint_palette_into(
    palette: &mut JointPalette3D,
    root: Option<Entity>,
    skin: &Skin3D,
    model: Affine3A,
    find: &mut dyn FnMut(Entity, &str) -> Option<Entity>,
    world_of: &dyn Fn(Entity) -> Affine3A,
    missing: &mut dyn FnMut(&str),
) -> Result<(), SkinRefused> {
    let found = skin
        .joints
        .iter()
        .map(|path| root.and_then(|root| find(root, path)));
    palette_of_found(palette, skin, found, model, world_of, missing)
}

/// [`joint_palette_into`] with `skin`'s joints already found, one per
/// path in its order (`None`: names nothing): what a draw list keeping
/// them from frame to frame poses with.
pub(crate) fn palette_of_found(
    palette: &mut JointPalette3D,
    skin: &Skin3D,
    found: impl Iterator<Item = Option<Entity>>,
    model: Affine3A,
    world_of: &dyn Fn(Entity) -> Affine3A,
    missing: &mut dyn FnMut(&str),
) -> Result<(), SkinRefused> {
    if skin.joints.len() > MAX_JOINTS {
        palette.fill([])?;
        return Err(SkinRefused::TooManyJoints {
            joints: skin.joints.len(),
        });
    }
    let undo = invertible(model).then(|| model.inverse());
    // A joint past what was found names nothing.
    let found = found.chain(std::iter::repeat(None));
    palette.fill(
        skin.joints
            .iter()
            .zip(found)
            .enumerate()
            .map(|(i, (path, joint))| {
                let Some(joint) = joint else {
                    missing(path);
                    return Affine3A::IDENTITY;
                };
                let Some(undo) = undo else {
                    return Affine3A::IDENTITY;
                };
                let bind = skin.inverse_binds.get(i).map_or(Affine3A::IDENTITY, |m| {
                    Affine3A::from_mat4(Mat4::from_cols_array(m))
                });
                undo * world_of(joint) * bind
            }),
    )
}

/// Whether `model` can be undone: finite, and not flattened.
fn invertible(model: Affine3A) -> bool {
    let det = model.matrix3.determinant();
    model.is_finite() && det.is_finite() && det.abs() > 1e-12
}
