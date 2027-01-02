//! Which of a view's point and spot lights cast shadows: the largest on
//! screen that fit the tiles, the last ones kept until another is clearly
//! larger.

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::{
    LampShadowSettings3D, LampShadows3D, PunctualLight, View3D, LAMP_TILES,
};

use super::Gathered3D;

/// How much larger on screen a light must be than one that has its tiles
/// to take them: 1.25, so two lights of about one size never trade a
/// shadow back and forth as the camera sways.
const CLEARLY_LARGER: f32 = 1.25;

/// A light nearer the eye than this counts as this near: its size stays a
/// number.
const NEAREST: f32 = 0.01;

/// A point or spot light of a view that would cast a shadow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CastingLamp3D {
    /// Its index in [`Lighting3D::punctual`](fanalor_render::render3d::Lighting3D::punctual).
    pub light: usize,
    /// Its entity.
    pub entity: Entity,
    /// Its shadow's biases.
    pub settings: LampShadowSettings3D,
}

/// The lights an eye's last view gave tiles to: what
/// [`Gathered3D::fit_lamps`] keeps them by. Kept per eye from frame to
/// frame, so each camera's choice is steady on its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LampChoice3D {
    chosen: Vec<Entity>,
}

impl LampChoice3D {
    /// The lights with tiles, the largest first.
    pub fn chosen(&self) -> &[Entity] {
        &self.chosen
    }
}

impl Gathered3D {
    /// Gives `tiles` tiles at most ([`LAMP_TILES`] the most there are) of a
    /// shadow map of `resolution`² texels a layer to the lights that would
    /// cast and are largest in `view`, into `lighting.lamp_shadows`; how
    /// many that `view` sees got none for want of a tile.
    ///
    /// Each light in turn, the largest first, takes the one tile (spot) or
    /// six (point) it needs if they are left, and is passed over if not.
    /// One of `choice`, the last view's, counts as 1.25 times its size: a
    /// still view chooses the same lights every frame — those it chose
    /// only move up, so they find their tiles again and none passed over
    /// finds room — and a light loses its tiles only to one clearly larger.
    /// `lighting.lamp_shadows` is `None` when no light gets one.
    pub fn fit_lamps(
        &mut self,
        view: &View3D,
        resolution: u32,
        tiles: usize,
        choice: &mut LampChoice3D,
    ) -> usize {
        let lights = &self.lighting.punctual;
        let mut ranked: Vec<(f32, &CastingLamp3D, &PunctualLight)> = self
            .casting_lamps
            .iter()
            .filter_map(|lamp| {
                let light = lights.get(lamp.light)?;
                let size = size_on_screen(view, light)?;
                let kept = choice.chosen.contains(&lamp.entity);
                Some((if kept { size * CLEARLY_LARGER } else { size }, lamp, light))
            })
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.light.cmp(&b.1.light)));
        choice.chosen.clear();
        let mut left = tiles.min(LAMP_TILES);
        let mut shadows = LampShadows3D::new(resolution);
        let mut without = 0;
        for (_, lamp, light) in ranked {
            let needed = LampShadows3D::tiles_for(light);
            if needed > left {
                without += 1;
            } else if shadows.cast(lamp.light, light, &lamp.settings) {
                left -= needed;
                choice.chosen.push(lamp.entity);
            }
        }
        self.lighting.lamp_shadows = (!shadows.lights().is_empty()).then_some(shadows);
        without
    }
}

/// How large what `light` reaches is in `view`, as a share of anything in
/// it: the ball around its light over its distance from the eye — its
/// radius alone in an orthographic view, where distance changes no size.
/// `None` when the view sees none of it.
fn size_on_screen(view: &View3D, light: &PunctualLight) -> Option<f32> {
    let (center, radius) = reach(light);
    if !view.frustum().intersects_sphere(center, radius) {
        return None;
    }
    if view.is_orthographic() {
        return Some(radius);
    }
    Some(radius / (center - view.eye).length().max(NEAREST))
}

/// The smallest ball around what `light` lights: a point light's own, a
/// spot light's cone's.
fn reach(light: &PunctualLight) -> (Vec3, f32) {
    let Some(spot) = light.spot else {
        return (light.position, light.range);
    };
    let (sin, cos) = spot.outer.clamp(0.0, std::f32::consts::FRAC_PI_2).sin_cos();
    let axis = spot.direction.normalize_or_zero();
    // Up to 45° the ball through the apex and the far rim; past it the
    // one the rim is the widest circle of.
    let (along, radius) = if cos * cos >= 0.5 {
        let radius = light.range / (2.0 * cos);
        (radius, radius)
    } else {
        (light.range * cos, light.range * sin)
    };
    (light.position + axis * along, radius)
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;
    use fanalor_render::glam::Affine3A;
    use fanalor_render::render3d::SpotCone;

    use super::*;
    use crate::{LightShadows3D, PointLight3D, SceneId, SpotLight3D, Transform3D};

    /// From the origin down −Z, 90° high, square.
    fn view_at(eye: Vec3) -> View3D {
        View3D::perspective(
            Affine3A::from_translation(eye),
            std::f32::consts::FRAC_PI_2,
            1.0,
            0.1,
            None,
        )
    }

    fn lamp(world: &mut World, at: Vec3, range: f32) -> Entity {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Transform3D::from_translation(at));
        world.insert(
            entity,
            PointLight3D {
                range,
                shadows: Some(LightShadows3D::default()),
                ..PointLight3D::default()
            },
        );
        entity
    }

    fn spot(world: &mut World, at: Vec3, range: f32) -> Entity {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Transform3D::from_translation(at));
        world.insert(
            entity,
            SpotLight3D {
                range,
                shadows: Some(LightShadows3D::default()),
                ..SpotLight3D::default()
            },
        );
        entity
    }

    fn fit(world: &World, view: &View3D, tiles: usize, choice: &mut LampChoice3D) -> usize {
        let mut gathered = super::super::gather_for(world, None, view);
        let without = gathered.fit_lamps(view, 2048, tiles, choice);
        let given = gathered.lighting.lamp_shadows;
        assert_eq!(
            given.as_ref().map_or(0, |l| l.lights().len()),
            choice.chosen.len()
        );
        assert!(given.is_none_or(|l| l.tiles().len() <= tiles.min(LAMP_TILES)));
        without
    }

    #[test]
    fn the_largest_on_screen_get_tiles_and_smaller_ones_what_is_left() {
        let mut world = World::new();
        let far = lamp(&mut world, Vec3::new(0.0, 0.0, -40.0), 5.0);
        let near = lamp(&mut world, Vec3::new(1.0, 0.0, -4.0), 5.0);
        let wide = lamp(&mut world, Vec3::new(0.0, 0.0, -40.0), 30.0);
        let torch = spot(&mut world, Vec3::new(0.0, 0.0, -60.0), 3.0);
        let behind = lamp(&mut world, Vec3::new(0.0, 0.0, 50.0), 5.0);
        let view = view_at(Vec3::ZERO);
        let mut choice = LampChoice3D::default();
        // Twelve tiles for two points, and the spot where no third fits.
        assert_eq!(
            fit(&world, &view, 16, &mut choice),
            1,
            "the far one goes without"
        );
        assert_eq!(choice.chosen(), [near, wide, torch]);
        assert!(!choice.chosen().contains(&far) && !choice.chosen().contains(&behind));
        // Fewer tiles: spots only, or none.
        let mut low = LampChoice3D::default();
        assert_eq!(fit(&world, &view, 4, &mut low), 3);
        assert_eq!(low.chosen(), [torch]);
        fit(&world, &view, 0, &mut low);
        assert!(low.chosen().is_empty());
        // One that stops asking for a shadow frees its tiles.
        world.get_mut::<PointLight3D>(wide).expect("a lamp").shadows = None;
        assert_eq!(fit(&world, &view, 16, &mut choice), 0);
        assert_eq!(choice.chosen(), [near, far, torch]);
    }

    #[test]
    fn a_light_keeps_its_tiles_until_another_is_clearly_larger() {
        let mut world = World::new();
        let left = lamp(&mut world, Vec3::new(-2.0, 0.0, -10.0), 5.0);
        let right = lamp(&mut world, Vec3::new(2.0, 0.0, -10.0), 5.0);
        let mut choice = LampChoice3D::default();
        // Room for one point light; the camera sways between them.
        fit(&world, &view_at(Vec3::new(-0.5, 0.0, 0.0)), 6, &mut choice);
        assert_eq!(choice.chosen(), [left]);
        for step in 0..40 {
            let x = if step % 2 == 0 { 0.6 } else { -0.6 };
            fit(&world, &view_at(Vec3::new(x, 0.0, 0.0)), 6, &mut choice);
            assert_eq!(choice.chosen(), [left], "step {step}");
        }
        // Walked up to, the other is clearly larger, and keeps them then.
        fit(&world, &view_at(Vec3::new(2.0, 0.0, -7.0)), 6, &mut choice);
        assert_eq!(choice.chosen(), [right]);
        fit(&world, &view_at(Vec3::new(-0.5, 0.0, 0.0)), 6, &mut choice);
        assert_eq!(choice.chosen(), [right]);
    }

    #[test]
    fn a_still_view_chooses_the_same_lights_every_frame() {
        let mut world = World::new();
        for i in 0..12 {
            let at = Vec3::new(i as f32 - 6.0, 0.0, -8.0 - (i * 7 % 5) as f32);
            if i % 3 == 0 {
                lamp(&mut world, at, 3.0 + (i % 4) as f32);
            } else {
                spot(&mut world, at, 2.0 + (i % 5) as f32);
            }
        }
        for tiles in 0..=LAMP_TILES {
            let view = view_at(Vec3::ZERO);
            let mut choice = LampChoice3D::default();
            fit(&world, &view, tiles, &mut choice);
            let first = choice.clone();
            for _ in 0..3 {
                fit(&world, &view, tiles, &mut choice);
                assert_eq!(choice, first, "{tiles} tiles");
            }
        }
    }

    #[test]
    fn a_spot_lights_ball_holds_its_cone() {
        for degrees in [5.0f32, 30.0, 45.0, 46.0, 70.0, 90.0] {
            let outer = degrees.to_radians();
            let light = PunctualLight {
                position: Vec3::new(1.0, 2.0, 3.0),
                color: [1.0; 3],
                energy: 1.0,
                range: 4.0,
                spot: Some(SpotCone {
                    direction: Vec3::NEG_Y,
                    inner: 0.0,
                    outer,
                }),
            };
            let (center, radius) = reach(&light);
            let rim = |turn: f32, t: f32| {
                let (s, c) = (t * outer).sin_cos();
                light.position + Vec3::new(s * turn.cos(), -c, s * turn.sin()) * light.range
            };
            for i in 0..8 {
                for t in [0.0, 0.5, 1.0] {
                    let at = rim(i as f32, t);
                    assert!((at - center).length() <= radius + 1e-4, "{degrees}°, {t}");
                }
            }
            assert!((light.position - center).length() <= radius + 1e-4);
            assert!(radius <= light.range + 1e-4);
        }
    }
}
