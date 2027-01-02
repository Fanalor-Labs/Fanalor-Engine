//! Which mesh instances a view sees: gathered from the world, then each
//! one's world bounds tested against the frustum.

use std::collections::HashSet;

use fanalor_assets::{meshes::MISSING_TINT, Handle, Material, MaterialDomain, Materials, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::glam::Affine3A;
use fanalor_render::render3d::{
    Aabb3, AlphaClass, Instance3D, InstanceRefused, JointPalette3D, Mesh3D, View3D, Winding,
};

use super::joints::SkinJoints;
use super::per_world::PerWorld;
use super::skins::Posing;
use super::surface::{DrawSurface3D, SpriteImages3D};
use super::warnings::Warnings;
use super::PARALLEL_FROM;
use crate::hierarchy::WorldTransforms3D;
use crate::mesh_instance3d::MeshInstance3D;

/// One mesh instance on its way to the list.
#[derive(Debug, Clone)]
pub(super) struct Candidate {
    pub entity: Entity,
    /// Which world it is of: 0 the list's own, `n` its `n`th merged one
    /// ([`Merged3D`](super::Merged3D)).
    pub source: u32,
    pub mesh: Handle<Mesh3D>,
    /// Its surface: a material file's, a sprite's, or the default.
    pub material: DrawSurface3D,
    /// Where that surface sorts: 0 for the default, a material file's
    /// slot above it, a sprite surface's in the top half
    /// ([`sprites`](super::sprites)).
    pub slot: u32,
    /// What the material's alpha does: opaque and masked front to back,
    /// blended back to front.
    pub alpha: AlphaClass,
    /// Whether the material shows both faces.
    pub double_sided: bool,
    /// Which shader it draws through, folded to 16 bits: 0 for the
    /// standard, the revision's low bits (never 0) for a custom one — what
    /// groups the materials of one shader so the pass switches pipelines
    /// less. A clash of two custom shaders only interleaves them.
    pub shader: u16,
    pub model: Affine3A,
    pub tint: [f32; 4],
    /// The light layers it is lit on.
    pub light_layers: u32,
    /// Whether it casts the shadowed sun's shadow (never when blended).
    pub cast_shadows: bool,
    /// Whether that shadow falls on it.
    pub receive_shadows: bool,
    /// Which of the frame's joint palettes bends it; `None` for a rigid
    /// mesh. A skinned candidate is drawn alone.
    pub skin: Option<u32>,
    /// The mesh's local box — posed, when skinned.
    pub bounds: Aabb3,
    /// How far, in metres, its material's `vertex_offset()` may move a
    /// vertex in the world: what its world box grows by on every side
    /// (#259). 0 for a material that moves none.
    pub margin: f32,
    /// Filled by [`cull`]: that box in the world, grown by `margin` —
    /// what it is culled, cast into a cascade and lit by.
    pub world_bounds: Aabb3,
    /// Filled by [`cull`]: `None` when it is not drawn.
    pub instance: Option<Instance3D>,
    /// Filled by [`cull`]: why a seen candidate has no instance.
    pub refused: Option<InstanceRefused>,
    /// Which way its model winds the mesh's fronts on screen.
    pub winding: Winding,
    /// How far in front of the eye its world bounds' centre is.
    pub depth: f32,
}

impl Candidate {
    /// The layers it takes decals on: a mesh's light layers, unless it is
    /// blended; none for a sprite or a UI panel, which are pictures
    /// themselves.
    pub fn decal_layers(&self) -> u32 {
        match self.material {
            DrawSurface3D::Sprite(_) => 0,
            _ if self.alpha == AlphaClass::Blend => 0,
            _ => self.light_layers,
        }
    }
}

/// Every mesh instance in `world`, placed: appended to `out`.
/// A model that is not finite is left out and warned about once per
/// entity in `warned.meshes`. Each instance's material is found in `materials`
/// (loaded before the frame: see the frame's material resolve); one that
/// is not loaded, will not draw or is not a surface material draws as the
/// default, the last two warned about once per entity in
/// `warned.materials`. Each is placed by `transforms`, the world's drawn
/// ones — between ticks, when interpolated. A skinned one is posed by
/// `skins`' rules ([`Posing`]), its joints kept in `joints` from rebuild
/// to rebuild, its palette made with them. One whose
/// material samples `hidden` — the render texture the camera draws into,
/// found through its images — is left out.
pub(super) fn gather(
    (world, transforms): (&World, &WorldTransforms3D),
    meshes: &mut Meshes,
    (materials, hidden): (Option<&Materials>, Hidden<'_>),
    out: &mut Vec<Candidate>,
    (warned, joints): (&mut Warnings, &mut SkinJoints),
    palettes: (&mut Vec<JointPalette3D>, &mut Vec<JointPalette3D>),
) {
    let mut posing = Posing::new(world, transforms, palettes, (&mut warned.skins, joints));
    for (entity, instance) in world.query::<MeshInstance3D>() {
        let Surface {
            material,
            alpha,
            double_sided,
            shader,
            margin,
        } = surface_of(entity, instance, materials, &mut warned.materials);
        if samples(material, materials, hidden) {
            continue;
        }
        let resolved = meshes.resolve(&instance.mesh);
        let Some(bounds) = meshes.bounds(resolved.handle) else {
            continue;
        };
        let model = transforms.drawn_in(world, entity);
        if !model.is_finite() {
            if warned.meshes.insert(entity) {
                log::warn!("{entity:?}'s 3D transform is not finite; its mesh is not drawn");
            }
            continue;
        }
        let (skin, bounds) =
            posing.pose(entity, model, meshes.skin_bounds(resolved.handle), bounds);
        out.push(Candidate {
            entity,
            source: 0,
            mesh: resolved.handle,
            material: material.map_or(DrawSurface3D::Default, DrawSurface3D::Material),
            slot: material.map_or(0, |m| m.index() + 1),
            alpha,
            double_sided,
            shader,
            model,
            tint: if resolved.missing {
                MISSING_TINT
            } else {
                instance.color
            },
            light_layers: instance.light_layers,
            cast_shadows: instance.cast_shadows && alpha != AlphaClass::Blend,
            receive_shadows: instance.receive_shadows,
            skin,
            bounds,
            margin,
            world_bounds: bounds,
            instance: None,
            refused: None,
            winding: Winding::of(&model),
            depth: 0.0,
        });
    }
}

/// What a mesh instance's material decides of its draw: the material it
/// draws through (`None` for the default white standard), its pipeline's
/// alpha class, sides and shader group, and how far it moves a vertex.
struct Surface {
    material: Option<Handle<Material>>,
    alpha: AlphaClass,
    double_sided: bool,
    shader: u16,
    margin: f32,
}

impl Surface {
    /// The default white standard: opaque, one side, moving nothing.
    const DEFAULT: Self = Self {
        material: None,
        alpha: AlphaClass::Opaque,
        double_sided: false,
        shader: 0,
        margin: 0.0,
    };
}

/// The render texture a camera draws into, and where to find the images
/// a material names: what a mesh is left out for sampling.
pub(super) type Hidden<'a> = Option<(Handle<fanalor_render::Texture>, &'a dyn SpriteImages3D)>;

/// Whether `material` samples `hidden`'s render texture in any slot.
fn samples(
    material: Option<Handle<Material>>,
    materials: Option<&Materials>,
    hidden: Hidden<'_>,
) -> bool {
    let (Some(material), Some(materials), Some((target, images))) = (material, materials, hidden)
    else {
        return false;
    };
    materials
        .get(material)
        .and_then(Material::surface)
        .is_some_and(|surface| {
            surface
                .textures
                .iter()
                .any(|path| images.find(path) == Some(target))
        })
}

/// `instance`'s material, if it draws through one, what picks its
/// pipeline — its alpha class, sidedness and shader group — and how far
/// its `vertex_offset()` may move a vertex. The default white standard
/// (opaque, one side, still) for none, for one not loaded, and — warned
/// about once for `entity` — for one that will not draw or is a sprite's.
fn surface_of(
    entity: Entity,
    instance: &MeshInstance3D,
    materials: Option<&Materials>,
    warned: &mut HashSet<Entity>,
) -> Surface {
    let default = Surface::DEFAULT;
    let (Some(path), Some(materials)) = (&instance.material, materials) else {
        return default;
    };
    let Some(handle) = materials.by_path_handle(path) else {
        return default;
    };
    let Some(material) = materials.get(handle) else {
        return default;
    };
    match material.surface() {
        Some(surface) => Surface {
            material: Some(handle),
            alpha: AlphaClass::of(surface.standard.alpha),
            double_sided: surface.standard.double_sided,
            shader: surface
                .custom
                .as_ref()
                .map_or(0, |custom| (custom.shader.revision() as u16).max(1)),
            margin: surface
                .custom
                .as_ref()
                .map_or(0.0, |custom| custom.vertex_offset_max()),
        },
        None => {
            if warned.insert(entity) {
                let why = match (&material.error, material.domain) {
                    (Some(error), _) => format!("it cannot be drawn with: {error}"),
                    (None, MaterialDomain::Sprite) => "it is a sprite material".to_owned(),
                    (None, MaterialDomain::Surface) => "it has no surface".to_owned(),
                };
                log::warn!(
                    "{entity:?}'s mesh names the material {}, but {why}; drawn as the default \
                     white standard",
                    path.as_str()
                );
            }
            default
        }
    }
}

/// Decides, for each of `candidates`, whether `view` sees it, and makes
/// its instance if so — across `jobs` when there are many.
pub(super) fn cull(candidates: &mut [Candidate], view: &View3D, jobs: Option<&JobPool>) {
    let frustum = view.frustum();
    let one = |candidate: &mut Candidate| {
        // Grown in the world, not the mesh: the offset is in metres
        // whatever the model's scale.
        let world = candidate
            .bounds
            .transformed(&candidate.model)
            .grown(candidate.margin);
        (candidate.instance, candidate.refused) = if frustum.intersects(&world) {
            match Instance3D::new(candidate.model, candidate.tint) {
                Ok(mut instance) => {
                    instance.set_receives_shadows(candidate.receive_shadows);
                    (Some(instance), None)
                }
                Err(why) => (None, Some(why)),
            }
        } else {
            (None, None)
        };
        candidate.depth = view.depth(world.center());
        candidate.world_bounds = world;
    };
    match jobs {
        Some(jobs) if candidates.len() >= PARALLEL_FROM => {
            jobs.for_each_chunk_mut(candidates, PARALLEL_FROM / 4, |_, chunk| {
                chunk.iter_mut().for_each(&one);
            });
        }
        _ => candidates.iter_mut().for_each(&one),
    }
}

/// Warns once per entity — in the `warned` of its candidate's world — about
/// each candidate whose model was seen but would not make an instance for
/// a reason worth saying: one whose normal matrix overflows. One collapsed
/// to a line or a point covers no pixel and is left out quietly.
pub(super) fn report(candidates: &[Candidate], worlds: &mut [PerWorld]) {
    for candidate in candidates {
        let Some(said) = worlds
            .get_mut(candidate.source as usize)
            .map(|w| &mut w.warned)
        else {
            continue;
        };
        if candidate.refused == Some(InstanceRefused::NotFinite)
            && said.meshes.insert(candidate.entity)
        {
            log::warn!(
                "{:?}'s 3D transform is too large to draw (its normals overflow); its mesh is \
                 not drawn",
                candidate.entity
            );
        }
    }
}
