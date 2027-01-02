//! The seen instances sorted and grouped into instanced draws.

use std::cmp::Ordering;

use fanalor_render::render3d::{Aabb3, AlphaClass, Instance3D};

use super::cull::Candidate;
use super::emitters::{self, EmitterDraw3D, Seen};
use super::Draw3D;

/// What the seen are sorted by: the order (for the opaque and masked the
/// pipeline above the shader group above the material, for the blended the
/// class alone), the mesh
/// (0 for the blended), the view depth, the entity index — and where the
/// candidate is. 24 bytes, so the sort moves that rather than a whole
/// candidate. A handle's slot alone tells two live materials or meshes
/// apart within one frame, so no generation is needed.
pub(super) type Key = (u64, u32, f32, u32, u32);

/// A run of keys of one pipeline, material and mesh: its nearest depth,
/// and where it starts and ends in the keys.
pub(super) type Run = (f32, usize, usize);

/// What an instance's lights and decals are chosen by.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reach {
    /// Its box in the world.
    pub bounds: Aabb3,
    /// The light layers it is lit on.
    pub light_layers: u32,
    /// The layers it takes decals on; 0 for what takes none.
    pub decal_layers: u32,
}

/// The pipeline: the alpha class above the vertex layout (skinned or
/// not) above the sides above the winding, so opaque sorts before masked
/// before blended.
fn pipeline(candidate: &Candidate) -> u32 {
    (candidate.alpha as u32) << 4
        | u32::from(candidate.skin.is_some()) << 3
        | u32::from(candidate.double_sided) << 2
        | candidate.winding as u32
}

/// The surface's slot, 0 for the default.
fn material(candidate: &Candidate) -> u32 {
    candidate.slot
}

/// Which draw a candidate belongs to: pipeline, material, mesh — and,
/// skinned, its own palette, so no two skinned instances share a draw.
pub(super) fn draw_of(candidate: &Candidate) -> (u32, u32, u32, u32) {
    (
        pipeline(candidate),
        material(candidate),
        candidate.mesh.index(),
        candidate.skin.map_or(0, |s| s + 1),
    )
}

/// Where the pipeline's bits start in the order: above the shader group
/// (16 bits) above the material's slot (32 bits).
const PIPELINE_SHIFT: u32 = 48;

/// Where the alpha class's bits start: above the layout, the sides and
/// the winding.
const CLASS_SHIFT: u32 = PIPELINE_SHIFT + 4;

/// An opaque or masked candidate's place in the order: its pipeline
/// above its shader group above its material.
pub(super) fn opaque_order(candidate: &Candidate) -> u64 {
    u64::from(pipeline(candidate)) << PIPELINE_SHIFT
        | u64::from(candidate.shader) << 32
        | u64::from(material(candidate))
}

fn is_blend(key: &Key) -> bool {
    (key.0 >> CLASS_SHIFT) as u32 == AlphaClass::Blend as u32
}

/// Opaque and masked: by pipeline → shader → material → mesh, front to back within
/// a mesh. Blended, after them: back to front, whatever their material.
fn order(a: &Key, b: &Key) -> Ordering {
    a.0.cmp(&b.0).then_with(|| {
        if is_blend(a) {
            b.2.total_cmp(&a.2).then(a.3.cmp(&b.3))
        } else {
            a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)).then(a.3.cmp(&b.3))
        }
    })
}

/// Sorts the seen of `candidates` and writes their draws into `draws` and
/// their instances into `instances`: the opaque and masked first, one draw
/// per pipeline, material and mesh, the draws of one pipeline and material
/// ordered by their nearest instance so the depth test rejects early; then
/// the blended, back to front, a draw per run of one pipeline, material and
/// mesh — what blends over must be drawn after what it blends over. Each
/// instance's entity goes into `entities`, whether it is a merged
/// world's into `merged`, and its world box and layers into `reach`,
/// beside it: what picks it, and what its lights and decals are chosen by.
/// The emitters `seen` split the blended runs they fall within, and their
/// draws go into `emitter_draws`, each naming the draw it is before.
/// `keys` and `runs` are scratch, kept for their storage.
pub(super) fn group(
    candidates: &[Candidate],
    (keys, runs): (&mut Vec<Key>, &mut Vec<Run>),
    instances: &mut Vec<Instance3D>,
    (entities, merged): (&mut Vec<fanalor_ecs::Entity>, &mut Vec<bool>),
    reach: &mut Vec<Reach>,
    draws: &mut Vec<Draw3D>,
    (seen, emitter_draws): (&mut Vec<Seen>, &mut Vec<EmitterDraw3D>),
) {
    keys.clear();
    keys.extend(
        candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.instance.is_some())
            .map(|(at, c)| {
                let blend = c.alpha == AlphaClass::Blend;
                // The blended are ordered by depth alone: their pipeline,
                // material and mesh only split the runs, below.
                let (order, mesh) = if blend {
                    (u64::from(AlphaClass::Blend as u32) << CLASS_SHIFT, 0)
                } else {
                    (opaque_order(c), c.mesh.index())
                };
                (order, mesh, c.depth, c.entity.index(), at as u32)
            }),
    );
    keys.sort_unstable_by(order);
    emitters::order(seen, keys, keys.partition_point(|key| !is_blend(key)));
    // Where a run may not go on, as an emitter is drawn there: in order, as
    // the emitters are.
    let mut cuts = seen.iter().map(|emitter| emitter.key).peekable();
    runs.clear();
    let mut start = 0;
    while start < keys.len() {
        while cuts.next_if(|&cut| cut <= start).is_some() {}
        let limit = cuts.peek().copied().unwrap_or(keys.len());
        let draw = draw_of(&candidates[keys[start].4 as usize]);
        let end = start
            + keys[start..limit]
                .iter()
                .take_while(|k| draw_of(&candidates[k.4 as usize]) == draw)
                .count();
        // A blended run's depth is its place in the back-to-front order.
        let depth = if is_blend(&keys[start]) {
            f32::INFINITY
        } else {
            keys[start].2
        };
        runs.push((depth, start, end));
        start = end;
    }
    // Opaque and masked runs: by pipeline and material, then nearest
    // first. Blended runs stay in their back-to-front order, after.
    runs.sort_by(|a, b| {
        let (ka, kb) = (&keys[a.1], &keys[b.1]);
        match (is_blend(ka), is_blend(kb)) {
            (false, false) => {
                ka.0.cmp(&kb.0)
                    .then(a.0.total_cmp(&b.0))
                    .then(a.1.cmp(&b.1))
            }
            _ => is_blend(ka).cmp(&is_blend(kb)).then(a.1.cmp(&b.1)),
        }
    });
    emitters::place(seen, runs, emitter_draws);
    for &(_, start, end) in runs.iter() {
        let first = instances.len() as u32;
        for key in &keys[start..end] {
            let candidate = &candidates[key.4 as usize];
            if let Some(instance) = candidate.instance {
                instances.push(instance);
                entities.push(candidate.entity);
                merged.push(candidate.source != 0);
                reach.push(Reach {
                    bounds: candidate.world_bounds,
                    light_layers: candidate.light_layers,
                    decal_layers: candidate.decal_layers(),
                });
            }
        }
        let head = &candidates[keys[start].4 as usize];
        draws.push(Draw3D {
            mesh: head.mesh,
            material: head.material,
            instances: first..instances.len() as u32,
            winding: head.winding,
            skin: head.skin,
        });
    }
}
