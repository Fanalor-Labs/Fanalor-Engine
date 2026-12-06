//! The component fields a clip can animate.

use serde::{Deserialize, Serialize};

use super::blend::Mixing;
use super::value::ValueKind;

/// One animatable field.
///
/// A closed list rather than a reflected path string ("Sprite.color"):
/// this engine has no reflection, and a typed list is checked when the clip
/// loads instead of each time it samples. A field joins by a variant, its
/// kind, and its two arms in [`read`](Self::read) and
/// [`write`](Self::write) — Godot's property tracks with the property
/// list spelled out.
///
/// A variant is named by what it writes, with its dimension where the other
/// dimension gets one of its own (docs/decisions/3d-overview.md, "Naming"). A renamed one
/// keeps its old name as a `serde` alias, so a clip written before still
/// reads; a save writes the new name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Property {
    /// `Transform2D::translation`, in the parent's space.
    #[serde(alias = "Translation")]
    Translation2D,
    /// `Transform2D::rotation`, radians. Not wrapped: keys at `0` and `2π`
    /// are a whole turn, which is what an author keying a spin means.
    #[serde(alias = "Rotation")]
    Rotation2D,
    /// `Transform2D::scale`.
    #[serde(alias = "Scale")]
    Scale2D,
    /// `Transform3D::translation`, in the parent's space.
    Translation3D,
    /// `Transform3D::rotation`, a unit quaternion. Between two keys it turns
    /// the short way round (less than half a turn per segment); in a mix,
    /// by `slerp`; in an additive layer, by composing rotations.
    Rotation3D,
    /// `Transform3D::scale`.
    Scale3D,
    /// `Sprite2D::color`, or a `Sprite3D`'s on an entity with that
    /// instead.
    SpriteColor,
    /// `Sprite2D::frame`, an index into its atlas — or a `Sprite3D`'s.
    SpriteFrame,
    /// `Text::color`.
    TextColor,
    /// `PointLight2D::color`; the keys' alpha is ignored.
    #[serde(alias = "LightColor")]
    PointLight2DColor,
    /// `PointLight2D::intensity`.
    #[serde(alias = "LightIntensity")]
    PointLight2DIntensity,
    /// `PointLight2D::radius`.
    #[serde(alias = "LightRadius")]
    PointLight2DRadius,
    /// `GlobalLight2D::color`; the keys' alpha is ignored.
    GlobalLightColor,
    /// `GlobalLight2D::intensity`.
    GlobalLightIntensity,
    /// `Tilemap::color`.
    TilemapColor,
    /// The colour of whichever 3D light the entity has — directional,
    /// point or spot; the keys' alpha is ignored.
    Light3DColor,
    /// The energy of whichever 3D light the entity has, in the light
    /// units' stored value: a torch flickers by keying it.
    Light3DEnergy,
    /// The range of the entity's point or spot light, metres. A
    /// directional light has none.
    Light3DRange,
    /// `MeshInstance3D::color`, which multiplies its material's base
    /// colour: a mesh flashes by keying it.
    MeshColor,
}

impl Property {
    /// Every property, in the order an editor lists them.
    pub const ALL: [Self; 19] = [
        Self::Translation2D,
        Self::Rotation2D,
        Self::Scale2D,
        Self::Translation3D,
        Self::Rotation3D,
        Self::Scale3D,
        Self::SpriteColor,
        Self::SpriteFrame,
        Self::TextColor,
        Self::PointLight2DColor,
        Self::PointLight2DIntensity,
        Self::PointLight2DRadius,
        Self::GlobalLightColor,
        Self::GlobalLightIntensity,
        Self::TilemapColor,
        Self::Light3DColor,
        Self::Light3DEnergy,
        Self::Light3DRange,
        Self::MeshColor,
    ];

    /// The kind of value its keys hold.
    pub fn kind(self) -> ValueKind {
        match self {
            Self::Translation2D | Self::Scale2D => ValueKind::Vec2,
            Self::Rotation2D
            | Self::PointLight2DIntensity
            | Self::PointLight2DRadius
            | Self::GlobalLightIntensity
            | Self::Light3DEnergy
            | Self::Light3DRange => ValueKind::Float,
            Self::SpriteColor
            | Self::TextColor
            | Self::PointLight2DColor
            | Self::GlobalLightColor
            | Self::TilemapColor
            | Self::Light3DColor
            | Self::MeshColor => ValueKind::Color,
            Self::SpriteFrame => ValueKind::Int,
            Self::Translation3D | Self::Scale3D => ValueKind::Vec3,
            Self::Rotation3D => ValueKind::Quat,
        }
    }

    /// How two clips' values of it mix in a blend: a rotation the short way
    /// round (a 2D angle as a number, a 3D one by `slerp`), a frame by
    /// switching, everything else linearly.
    ///
    /// Not the same as how one clip moves between its own keys: a rotation
    /// keyed `0` then `2π` is a whole turn (see [`Rotation2D`](Self::Rotation2D)),
    /// but two clips holding those angles mean one pose.
    pub fn mixing(self) -> Mixing {
        match (self, self.kind()) {
            (Self::Rotation2D, _) => Mixing::Angle,
            (_, ValueKind::Quat) => Mixing::Quaternion,
            (_, ValueKind::Int) => Mixing::Discrete,
            _ => Mixing::Linear,
        }
    }

    /// What an editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Translation2D => "position",
            Self::Rotation2D => "rotation",
            Self::Scale2D => "scale",
            Self::Translation3D => "3D position",
            Self::Rotation3D => "3D rotation",
            Self::Scale3D => "3D scale",
            Self::SpriteColor => "sprite colour",
            Self::SpriteFrame => "sprite frame",
            Self::TextColor => "text colour",
            Self::PointLight2DColor => "light colour",
            Self::PointLight2DIntensity => "light intensity",
            Self::PointLight2DRadius => "light radius",
            Self::GlobalLightColor => "global light colour",
            Self::GlobalLightIntensity => "global light intensity",
            Self::TilemapColor => "tilemap colour",
            Self::Light3DColor => "3D light colour",
            Self::Light3DEnergy => "3D light energy",
            Self::Light3DRange => "3D light range",
            Self::MeshColor => "mesh colour",
        }
    }
}

mod access;
mod light3d;

#[cfg(test)]
mod tests;
