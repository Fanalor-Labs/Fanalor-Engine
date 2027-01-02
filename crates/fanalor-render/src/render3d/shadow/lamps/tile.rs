//! The tiles a view's point and spot lights cast through: each a square
//! perspective view from its light.

use std::ops::Range;

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec3};

use super::settings::LampShadowSettings3D;
use crate::render3d::bounds::Aabb3;
use crate::render3d::frustum::Frustum;
use crate::render3d::lighting::PunctualLight;

/// How many tiles the lamps' layer is cut into along each side.
pub const LAMP_GRID: u32 = 4;

/// How many tiles the lamps' layer holds.
pub const LAMP_TILES: usize = (LAMP_GRID * LAMP_GRID) as usize;

/// How many tiles a point light takes: a cube's faces.
pub const POINT_TILES: usize = 6;

/// How many texels of a tile's border lie outside what it must cover: a
/// point at a face's edge is moved up to two by its bias, and a tap half a
/// texel off it blends texels half a texel further — all its own tile's.
const MARGIN_TEXELS: f32 = 3.0;

/// The smallest tile fitted: under it the margin is most of it.
const MIN_TILE: u32 = 16;

/// The widest spot light a tile looks through, from its axis: 80°, where a
/// flat tile is already 5.7 times as wide as it is far. What a wider cone
/// lights past it is lit without a shadow.
const MAX_SPOT_HALF_ANGLE: f32 = 80.0 * std::f32::consts::PI / 180.0;

/// The narrowest, so a cone of no angle has a tile of some width.
const MIN_SPOT_HALF_ANGLE: f32 = 0.5 * std::f32::consts::PI / 180.0;

/// The nearest a caster may be to its light, in metres, or this share of
/// the light's range if that is nearer: what is closer — the bulb's own
/// glass — casts nothing.
const NEAR: f32 = 0.05;
const NEAR_OF_RANGE: f32 = 0.01;

/// A point light's faces, in the order `lamps3d.wgsl`'s `lamp3d_face` names
/// them: the way each looks and its up.
const FACES: [(Vec3, Vec3); POINT_TILES] = [
    (Vec3::X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::Z),
    (Vec3::Z, Vec3::Y),
    (Vec3::NEG_Z, Vec3::Y),
];

/// One tile: a square perspective view from its light, standard depth (0
/// near it, 1 at its range).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampTile3D {
    /// The world to the tile's clip space: what its casters are drawn
    /// through.
    pub view_proj: Mat4,
    /// Where its light is.
    pub position: Vec3,
    /// The way it looks, unit length.
    pub forward: Vec3,
    /// Its light's range, in metres.
    pub range: f32,
    /// One texel's width in the world, in metres, for each metre along
    /// `forward` from the light.
    pub texel: f32,
    /// From the light — a point less its position — to the tile's clip
    /// space: what a receiver is read through, exact however far from the
    /// origin the light stands.
    pub(super) from_light: Mat4,
    frustum: Frustum,
}

impl LampTile3D {
    /// A tile of `side` texels at `position`, looking along `forward` with
    /// `up` up, seeing `half` radians from its axis inside its margin, to
    /// `range`.
    fn new(position: Vec3, (forward, up): (Vec3, Vec3), half: f32, range: f32, side: u32) -> Self {
        let side = side as f32;
        let inner = side - 2.0 * MARGIN_TEXELS;
        let wide = half.tan() * side / inner;
        let near = NEAR.min(range * NEAR_OF_RANGE);
        let projection = directx::perspective(2.0 * wide.atan(), 1.0, near, range);
        let from_light = projection * look_to_mat4(Vec3::ZERO, forward, up);
        let view_proj = projection * look_to_mat4(position, forward, up);
        Self {
            view_proj,
            position,
            forward,
            range,
            texel: 2.0 * wide / side,
            from_light,
            frustum: Frustum::from_view_projection(view_proj),
        }
    }

    /// Whether something within `world` may cast a shadow into the tile:
    /// it reaches the light's range and the tile's view.
    pub fn may_shadow(&self, world: &Aabb3) -> bool {
        let nearest = self.position.clamp(world.min, world.max);
        (nearest - self.position).length_squared() <= self.range * self.range
            && self.frustum.intersects(world)
    }
}

/// One light that casts: which, its tiles and how its receivers are
/// biased.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampShadow3D {
    /// Which of the frame's point and spot lights
    /// ([`Lighting3D::punctual`](crate::render3d::Lighting3D::punctual))
    /// casts.
    pub light: usize,
    /// Its first tile in [`LampShadows3D::tiles`]; a point light's other
    /// five follow.
    pub first: usize,
    /// What it is biased by, drawn with.
    pub settings: LampShadowSettings3D,
}

/// The point and spot lights casting shadows in one view, and the tiles
/// they cast through.
#[derive(Debug, Clone, PartialEq)]
pub struct LampShadows3D {
    resolution: u32,
    lights: Vec<LampShadow3D>,
    tiles: Vec<LampTile3D>,
}

impl LampShadows3D {
    /// None yet, for a shadow map of `resolution`² texels a layer: what
    /// the sun's cascades are fitted to
    /// ([`Renderer::shadow_resolution`](crate::Renderer::shadow_resolution)).
    pub fn new(resolution: u32) -> Self {
        Self {
            resolution,
            lights: Vec::new(),
            tiles: Vec::new(),
        }
    }

    /// How many tiles `light` takes: a spot light one, a point light six.
    pub fn tiles_for(light: &PunctualLight) -> usize {
        if light.spot.is_some() {
            1
        } else {
            POINT_TILES
        }
    }

    /// Gives the light at index `at` of the frame's, `light`, its tiles,
    /// biased by `settings`; whether it was. Not when the layer has no
    /// room for them, its tiles are under 16 texels, the light is not one
    /// of the frame's first
    /// [`MAX_PUNCTUAL`](crate::render3d::MAX_PUNCTUAL), or it gives no
    /// light a shadow can be fitted to: a broken number, no range, a spot
    /// with no direction.
    pub fn cast(
        &mut self,
        at: usize,
        light: &PunctualLight,
        settings: &LampShadowSettings3D,
    ) -> bool {
        let side = self.tile_side();
        if side < MIN_TILE
            || at >= crate::render3d::MAX_PUNCTUAL
            || self.tiles.len() + Self::tiles_for(light) > LAMP_TILES
            || light.is_broken()
            || light.range <= 0.0
        {
            return false;
        }
        let first = self.tiles.len();
        match light.spot {
            Some(spot) => {
                let axis = spot.direction.normalize_or_zero();
                if axis == Vec3::ZERO || !axis.is_finite() || !spot.outer.is_finite() {
                    return false;
                }
                let up = if axis.y.abs() > 0.99 {
                    Vec3::NEG_Z
                } else {
                    Vec3::Y
                };
                let half = spot.outer.clamp(MIN_SPOT_HALF_ANGLE, MAX_SPOT_HALF_ANGLE);
                self.tiles.push(LampTile3D::new(
                    light.position,
                    (axis, up),
                    half,
                    light.range,
                    side,
                ));
            }
            None => self.tiles.extend(FACES.iter().map(|&look| {
                let half = std::f32::consts::FRAC_PI_4;
                LampTile3D::new(light.position, look, half, light.range, side)
            })),
        }
        self.lights.push(LampShadow3D {
            light: at,
            first,
            settings: settings.sanitized(),
        });
        true
    }

    /// The lights casting, in the order they were given tiles.
    pub fn lights(&self) -> &[LampShadow3D] {
        &self.lights
    }

    /// Whether a light's tiles can cover all it lights: not a spot light's
    /// whose cone is wider than 80° from its axis, lit without a shadow past
    /// that.
    pub fn covers(light: &PunctualLight) -> bool {
        !light.spot.is_some_and(|s| s.outer > MAX_SPOT_HALF_ANGLE)
    }

    /// Which of [`tiles`](Self::tiles) are `light`'s: one, or a point
    /// light's six.
    pub fn tiles_of(&self, light: &LampShadow3D) -> Range<usize> {
        let first = light.first.min(self.tiles.len());
        let next = self.lights.iter().map(|l| l.first).filter(|f| *f > first);
        first..next.min().unwrap_or(self.tiles.len())
    }

    /// Their tiles, [`LAMP_TILES`] at most.
    pub fn tiles(&self) -> &[LampTile3D] {
        &self.tiles
    }

    /// The shadow map side they are fitted for, in texels.
    pub fn resolution(&self) -> u32 {
        self.resolution
    }

    /// A tile's side, in texels.
    pub fn tile_side(&self) -> u32 {
        self.resolution / LAMP_GRID
    }
}

#[cfg(test)]
#[path = "tile_tests.rs"]
mod tests;
