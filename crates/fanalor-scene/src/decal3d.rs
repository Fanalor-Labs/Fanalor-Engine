//! A picture, a disc or a ring laid over the surfaces of a place.

mod age;
mod leave;
mod resolve;
#[cfg(test)]
mod tests;

use fanalor_assets::AssetPath;
use fanalor_render::glam::{Mat3, Quat, Vec3};
use fanalor_render::render3d::{DecalShows3D, Decals3D};
use fanalor_render::texture::TextureUse;
use serde::{Deserialize, Serialize};

pub use age::advance;
pub use leave::{hold_to, leave};
pub use resolve::resolve_world;

use crate::light::{all_light_layers, is_all_light_layers};
use crate::light3d::{is_one, is_white, one, white};
use crate::Transform3D;

/// What a [`Decal3D`] lays on what is in its box, seen down its −Y.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum DecalMark3D {
    /// A disc touching the box's sides — an ellipse in one that is not
    /// square — sharp at any size.
    #[default]
    Disc,
    /// A ring touching the box's sides, sharp at any size: an area's edge.
    Ring {
        /// How wide its line is, in metres, drawn inward from the sides; as
        /// wide as the box reaches the middle, it is a disc.
        width: f32,
    },
    /// An image over the whole box: its top toward the box's −Z, its right
    /// toward +X. A [`CameraTarget`](crate::CameraTarget)'s is live.
    Picture(AssetPath),
}

/// Lays a picture, a disc or a ring over the surfaces inside its box, down
/// its entity's −Y — Godot's `Decal`, Unity's `DecalProjector`, Unreal's
/// `DecalActor` — before the light: a footprint, a scorch, a poster, the
/// ring of an area.
///
/// It covers the surface's base colour, and its metal and its glow with
/// it; the surface's roughness and its normals stay, and the sun, the
/// shadows and the lamps fall on it as on the surface. Every opaque and
/// masked [`MeshInstance3D`](crate::MeshInstance3D) that shares a layer
/// with it takes it, whatever its material; a blended one, a sprite, a
/// particle and a UI panel take none.
///
/// The box stays where its entity is, not on the meshes in it: one that
/// moves through slides under the decal, as in Godot, and a skinned one is
/// painted where its posed surface is. A child of a moving entity follows
/// it, for a decal on something that moves as a whole.
///
/// A view draws 64, a mesh sixteen of those that reach it: where there are
/// more, the higher [`order`](Self::order) first, and among equals the
/// nearest, and nearest the middle of the view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decal3D {
    /// The box, in metres: across, how deep it reaches — half above its
    /// entity and half under it — and along. Scaled with the entity. 1 m
    /// each way, the default, is not written.
    #[serde(default = "default_size", skip_serializing_if = "is_default_size")]
    pub size: Vec3,
    /// What it shows. A disc, the default, is not written.
    #[serde(default, skip_serializing_if = "is_disc")]
    pub mark: DecalMark3D,
    /// Linear RGB, multiplying a picture's. White, the default, is not
    /// written.
    #[serde(default = "white", skip_serializing_if = "is_white")]
    pub color: [f32; 3],
    /// How much of what is under it it covers, multiplying a picture's
    /// alpha. 1, the default, is not written.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f32,
    /// How many times its colour it gives off as light: 0, the default and
    /// not written, leaves it to the lights, and above 0 it shows in the
    /// dark. In the units of a surface's `emissive`; on an `unlit` surface,
    /// over the colour that shows there anyway.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub emission: f32,
    /// How much a face loses of it for being turned away from the box's +Y:
    /// at 1, the default and not written, one turned 60° or less has all of
    /// it and one turned 90° none; at 0 every face in the box has all of it,
    /// a wall's the colour of its edge drawn out.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub normal_fade: f32,
    /// The layers that take it: a mesh does only if its `light_layers` share
    /// a bit with these, as for a light. Every bit, the default, is not
    /// written.
    #[serde(
        default = "all_light_layers",
        skip_serializing_if = "is_all_light_layers"
    )]
    pub layers: u32,
    /// Which covers which where two meet: the higher. At the same order the
    /// later left by [`leave`] does, over those of the scene. Where there are
    /// more than are drawn, the lower are left out first. 0, the default, is
    /// not written.
    #[serde(default, skip_serializing_if = "is_no_order")]
    pub order: i32,
    /// Seconds until its entity is despawned, counted while the simulation
    /// runs. `None`, the default and not written, keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<f32>,
    /// How many of the last of those seconds it fades out over. 0, the
    /// default and not written, goes at once; without a `lifetime` it does
    /// nothing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_out: f32,
    /// How old it is, and when it was left. Runtime only, so a saved scene's
    /// start anew.
    ///
    /// Public only so `Decal3D { opacity: 0.5, ..Default::default() }` works
    /// outside this crate; its contents are not.
    #[serde(skip)]
    pub state: DecalState3D,
}

/// What a [`Decal3D`] keeps as it lives.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DecalState3D {
    /// Seconds lived.
    age: f32,
    /// Its place among those [`leave`] left in its world, from 1; 0 for
    /// one placed any other way.
    left: u64,
}

fn default_size() -> Vec3 {
    Vec3::ONE
}

fn is_default_size(size: &Vec3) -> bool {
    *size == default_size()
}

fn is_disc(mark: &DecalMark3D) -> bool {
    *mark == DecalMark3D::Disc
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn is_no_order(order: &i32) -> bool {
    *order == 0
}

impl Default for Decal3D {
    fn default() -> Self {
        Self {
            size: default_size(),
            mark: DecalMark3D::default(),
            color: white(),
            opacity: one(),
            emission: 0.0,
            normal_fade: one(),
            layers: all_light_layers(),
            order: 0,
            lifetime: None,
            fade_out: 0.0,
            state: DecalState3D::default(),
        }
    }
}

impl Decal3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Decal3D";

    /// The image at `path`, in a box `size` metres.
    pub fn picture(path: AssetPath, size: Vec3) -> Self {
        Self {
            size,
            mark: DecalMark3D::Picture(path),
            ..Self::default()
        }
    }

    /// A ring of `radius` metres, its line `width` wide inward, reaching a
    /// metre above and under its entity: the edge of an area.
    pub fn ring(radius: f32, width: f32) -> Self {
        Self {
            size: Vec3::new(radius * 2.0, 2.0, radius * 2.0),
            mark: DecalMark3D::Ring { width },
            ..Self::default()
        }
    }

    /// A disc of `radius` metres, reaching a metre above and under its
    /// entity.
    pub fn disc(radius: f32) -> Self {
        Self {
            mark: DecalMark3D::Disc,
            ..Self::ring(radius, 0.0)
        }
    }

    /// Where a decal lies on a surface at `point` facing `normal` — a ray's
    /// hit — with its picture's top `toward` where it can: a footprint's the
    /// way its foot points. With `toward` along the normal, or either of no
    /// length, any way round will do.
    pub fn lying(point: Vec3, normal: Vec3, toward: Vec3) -> Transform3D {
        let up = normal.try_normalize().unwrap_or(Vec3::Y);
        let back = (-toward).reject_from_normalized(up).try_normalize();
        let back = back.unwrap_or_else(|| up.any_orthonormal_vector());
        let turned = Mat3::from_cols(up.cross(back), up, back);
        Transform3D::from_translation(point).with_rotation(Quat::from_mat3(&turned).normalize())
    }

    /// The image it shows and what it reads it as, for its smaller levels;
    /// `None` for a disc or a ring.
    pub fn whole_image(&self) -> Option<(&AssetPath, TextureUse)> {
        match &self.mark {
            DecalMark3D::Picture(path) => Some((path, Decals3D::READ_AS)),
            _ => None,
        }
    }

    /// Seconds it has lived, while the simulation ran.
    pub fn age(&self) -> f32 {
        self.state.age
    }

    /// Whether its lifetime is over.
    pub fn is_finished(&self) -> bool {
        self.lifetime
            .is_some_and(|lifetime| self.state.age >= lifetime)
    }

    /// Its opacity now: what `fade_out` has left of it near its end. All of
    /// it with a lifetime or a fade that is no number, or has no end.
    pub fn opacity_now(&self) -> f32 {
        let fades = self.fade_out > 0.0 && self.fade_out.is_finite();
        let Some(lifetime) = self.lifetime.filter(|l| fades && l.is_finite()) else {
            return self.opacity;
        };
        self.opacity * ((lifetime - self.state.age) / self.fade_out).clamp(0.0, 1.0)
    }

    /// What a value it cannot draw with makes of it, if anything: shown by
    /// the inspector. A box of nothing draws nothing, quietly — a ring
    /// growing from no size starts at one.
    pub fn problem(&self) -> Option<&'static str> {
        let width = match self.mark {
            DecalMark3D::Ring { width } => width,
            _ => 0.0,
        };
        let numbers = [self.opacity, self.emission, self.normal_fade, width];
        if !self.size.is_finite() {
            Some("its size is not a number; it is not drawn")
        } else if !self.color.iter().all(|c| c.is_finite() && *c >= 0.0) {
            Some("its colour is negative or not a number; drawn as 0")
        } else if !numbers.iter().all(|n| n.is_finite()) {
            Some("one of its numbers is not one; drawn as 0")
        } else if self.size.abs().min_element() == 0.0 {
            Some("a side of its box is 0; it is not drawn")
        } else if self.lifetime.is_some_and(f32::is_nan) {
            Some("its lifetime is not a number; it never ends")
        } else if !self.fade_out.is_finite() {
            Some("its fade out is not a number; it goes at once")
        } else {
            None
        }
    }

    /// What it shows, for the renderer: a picture as the one numbered
    /// `picture` of the frame's.
    pub(crate) fn shows(&self, picture: u32) -> DecalShows3D {
        match self.mark {
            DecalMark3D::Disc => DecalShows3D::Disc,
            DecalMark3D::Ring { width } => DecalShows3D::Ring { width },
            DecalMark3D::Picture(_) => DecalShows3D::Picture(picture),
        }
    }

    /// What it is laid by, the last over the rest: its order, then the
    /// later left.
    pub(crate) fn laid_by(&self) -> (i32, u64) {
        (self.order, self.state.left)
    }
}
