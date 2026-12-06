//! Reading and writing a property on an entity: each variant's arms.

use fanalor_ecs::{Entity, World};

use super::super::value::Value;
use super::light3d;
use super::Property;
use crate::{
    GlobalLight2D, MeshInstance3D, PointLight2D, Sprite2D, Sprite3D, Text, Tilemap, Transform2D,
    Transform3D,
};

impl Property {
    /// Its value on `entity` now, or `None` without the component.
    pub fn read(self, world: &World, entity: Entity) -> Option<Value> {
        let rgb = |c: [f32; 3]| Value::Color([c[0], c[1], c[2], 1.0]);
        Some(match self {
            Self::Translation2D => Value::Vec2(world.get::<Transform2D>(entity)?.translation),
            Self::Rotation2D => Value::Float(world.get::<Transform2D>(entity)?.rotation),
            Self::Scale2D => Value::Vec2(world.get::<Transform2D>(entity)?.scale),
            Self::Translation3D => Value::Vec3(world.get::<Transform3D>(entity)?.translation),
            Self::Rotation3D => Value::Quat(world.get::<Transform3D>(entity)?.rotation),
            Self::Scale3D => Value::Vec3(world.get::<Transform3D>(entity)?.scale),
            Self::SpriteColor => Value::Color(match world.get::<Sprite2D>(entity) {
                Some(sprite) => sprite.color,
                None => world.get::<Sprite3D>(entity)?.color,
            }),
            Self::SpriteFrame => Value::Int(i64::from(match world.get::<Sprite2D>(entity) {
                Some(sprite) => sprite.frame,
                None => world.get::<Sprite3D>(entity)?.frame,
            })),
            Self::TextColor => Value::Color(world.get::<Text>(entity)?.color),
            Self::PointLight2DColor => rgb(world.get::<PointLight2D>(entity)?.color),
            Self::PointLight2DIntensity => {
                Value::Float(world.get::<PointLight2D>(entity)?.intensity)
            }
            Self::PointLight2DRadius => Value::Float(world.get::<PointLight2D>(entity)?.radius),
            Self::GlobalLightColor => rgb(world.get::<GlobalLight2D>(entity)?.color),
            Self::GlobalLightIntensity => {
                Value::Float(world.get::<GlobalLight2D>(entity)?.intensity)
            }
            Self::TilemapColor => Value::Color(world.get::<Tilemap>(entity)?.color),
            Self::Light3DColor => rgb(light3d::color(world, entity)?),
            Self::Light3DEnergy => Value::Float(light3d::energy(world, entity)?),
            Self::Light3DRange => Value::Float(light3d::range(world, entity)?),
            Self::MeshColor => Value::Color(world.get::<MeshInstance3D>(entity)?.color),
        })
    }

    /// Sets it on `entity` to `value`. Answers whether it could: `false`
    /// without the component, or for a value of another kind.
    ///
    /// Clamped where the field has a floor — a light's intensity, energy,
    /// radius, range and a 3D light's colour at zero, a frame at zero —
    /// since a key typed into a file is not checked by an inspector's
    /// range. A 3D rotation is written unit length
    /// ([`Value::usable`]); one with no usable length (zero, or so long
    /// its square overflows) is refused, `false`.
    pub fn write(self, world: &mut World, entity: Entity, value: Value) -> bool {
        let written = match (self, value) {
            (Self::Translation2D, Value::Vec2(v)) => world
                .get_mut::<Transform2D>(entity)
                .map(|t| t.translation = v),
            (Self::Rotation2D, Value::Float(v)) => {
                world.get_mut::<Transform2D>(entity).map(|t| t.rotation = v)
            }
            (Self::Scale2D, Value::Vec2(v)) => {
                world.get_mut::<Transform2D>(entity).map(|t| t.scale = v)
            }
            (Self::Translation3D, Value::Vec3(v)) => world
                .get_mut::<Transform3D>(entity)
                .map(|t| t.translation = v),
            (Self::Rotation3D, Value::Quat(q)) => match Value::Quat(q).usable() {
                Some(Value::Quat(q)) => {
                    world.get_mut::<Transform3D>(entity).map(|t| t.rotation = q)
                }
                _ => None,
            },
            (Self::Scale3D, Value::Vec3(v)) => {
                world.get_mut::<Transform3D>(entity).map(|t| t.scale = v)
            }
            (Self::SpriteColor, Value::Color(c)) => match world.get_mut::<Sprite2D>(entity) {
                Some(sprite) => {
                    sprite.color = c;
                    Some(())
                }
                None => world.get_mut::<Sprite3D>(entity).map(|s| s.color = c),
            },
            (Self::SpriteFrame, Value::Int(i)) => {
                let frame = i.clamp(0, i64::from(u32::MAX)) as u32;
                match world.get_mut::<Sprite2D>(entity) {
                    Some(sprite) => {
                        sprite.frame = frame;
                        Some(())
                    }
                    None => world.get_mut::<Sprite3D>(entity).map(|s| s.frame = frame),
                }
            }
            (Self::TextColor, Value::Color(c)) => {
                world.get_mut::<Text>(entity).map(|t| t.color = c)
            }
            (Self::PointLight2DColor, Value::Color(c)) => world
                .get_mut::<PointLight2D>(entity)
                .map(|l| l.color = [c[0], c[1], c[2]]),
            (Self::PointLight2DIntensity, Value::Float(v)) => world
                .get_mut::<PointLight2D>(entity)
                .map(|l| l.intensity = v.max(0.0)),
            (Self::PointLight2DRadius, Value::Float(v)) => world
                .get_mut::<PointLight2D>(entity)
                .map(|l| l.radius = v.max(0.0)),
            (Self::GlobalLightColor, Value::Color(c)) => world
                .get_mut::<GlobalLight2D>(entity)
                .map(|l| l.color = [c[0], c[1], c[2]]),
            (Self::GlobalLightIntensity, Value::Float(v)) => world
                .get_mut::<GlobalLight2D>(entity)
                .map(|l| l.intensity = v.max(0.0)),
            (Self::TilemapColor, Value::Color(c)) => {
                world.get_mut::<Tilemap>(entity).map(|m| m.color = c)
            }
            (Self::Light3DColor, Value::Color(c)) => {
                light3d::set_color(world, entity, [c[0], c[1], c[2]].map(|v| v.max(0.0)))
            }
            (Self::Light3DEnergy, Value::Float(v)) => {
                light3d::set_energy(world, entity, v.max(0.0))
            }
            (Self::Light3DRange, Value::Float(v)) => light3d::set_range(world, entity, v.max(0.0)),
            (Self::MeshColor, Value::Color(c)) => {
                world.get_mut::<MeshInstance3D>(entity).map(|m| m.color = c)
            }
            _ => None,
        };
        written.is_some()
    }
}
