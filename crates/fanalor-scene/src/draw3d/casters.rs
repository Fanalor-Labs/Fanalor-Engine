//! What casts into each of the view's shadow cascades.

use std::ops::Range;

use fanalor_render::render3d::{Instance3D, ShadowCascades3D, MAX_CASCADES};

use super::cull::Candidate;
use super::group::{draw_of, opaque_order};
use super::{Draw3D, DrawList3D};

/// A caster's place in the order its light draws it in — order, mesh,
/// candidate.
pub(super) type CasterKey = (u64, u32, u32);

impl DrawList3D {
    /// Fills the list's casters for `shadow`'s cascades — each cascade's
    /// instances that cast ([`MeshInstance3D::cast_shadows`](crate::MeshInstance3D::cast_shadows),
    /// never a blended one) and may shadow its box
    /// ([`Cascade3D::may_shadow`](fanalor_render::render3d::Cascade3D::may_shadow)),
    /// seen by the view or not — grouped into a draw per pipeline,
    /// material and mesh, as the opaque are — a skinned one alone, with
    /// its palette in [`skins`](Self::skins). One in two cascades is drawn
    /// in both. `None` empties them. Call after
    /// [`rebuild`](Self::rebuild), whose candidates it reads.
    pub fn cast_shadows(&mut self, shadow: Option<&ShadowCascades3D>) {
        self.casters.clear();
        self.caster_draws.clear();
        self.cascade_draws = Default::default();
        let Some(shadow) = shadow else {
            return;
        };
        for (at, cascade) in shadow.cascades.iter().enumerate().take(MAX_CASCADES) {
            sort_casters(&self.candidates, &mut self.caster_keys, |c| {
                cascade.may_shadow(&c.world_bounds)
            });
            self.cascade_draws[at] = group_casters(
                &self.candidates,
                &self.caster_keys,
                |_| true,
                (&mut self.casters, &mut self.caster_draws),
            );
        }
    }
}

/// Fills `keys` with those of `candidates` that cast and `reaches` keeps,
/// in the order they are drawn.
pub(super) fn sort_casters(
    candidates: &[Candidate],
    keys: &mut Vec<CasterKey>,
    reaches: impl Fn(&Candidate) -> bool,
) {
    keys.clear();
    keys.extend(
        candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| c.cast_shadows && reaches(c))
            .map(|(i, c)| (opaque_order(c), c.mesh.index(), i as u32)),
    );
    keys.sort_unstable();
}

/// Appends the casters `keys` sorts that `sees` keeps to `instances`, and
/// a draw for each run of one pipeline, material and mesh to `draws`; which
/// draws they are.
pub(super) fn group_casters(
    candidates: &[Candidate],
    keys: &[CasterKey],
    sees: impl Fn(&Candidate) -> bool,
    (instances, draws): (&mut Vec<Instance3D>, &mut Vec<Draw3D>),
) -> Range<u32> {
    let first = draws.len() as u32;
    let mut run: Option<(u32, u32, u32, u32)> = None;
    for &(_, _, i) in keys {
        let candidate = &candidates[i as usize];
        if !sees(candidate) {
            continue;
        }
        // Seen, it has its instance; out of view, it is made here.
        let Some(instance) = candidate
            .instance
            .or_else(|| Instance3D::new(candidate.model, candidate.tint).ok())
        else {
            continue;
        };
        let draw = draw_of(candidate);
        if run != Some(draw) {
            run = Some(draw);
            let start = instances.len() as u32;
            draws.push(Draw3D {
                mesh: candidate.mesh,
                material: candidate.material,
                instances: start..start,
                winding: candidate.winding,
                skin: candidate.skin,
            });
        }
        instances.push(instance);
        if let Some(last) = draws.last_mut() {
            last.instances.end = instances.len() as u32;
        }
    }
    first..draws.len() as u32
}
