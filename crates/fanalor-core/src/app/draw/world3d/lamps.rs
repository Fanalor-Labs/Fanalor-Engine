//! Which point and spot lights each eye's shots give shadow tiles to,
//! kept from frame to frame.

use std::collections::HashMap;

use fanalor_render::render3d::View3D;
use fanalor_scene::lighting3d::{Gathered3D, LampChoice3D};

/// Each eye's chosen lights, by the eye
/// ([`Look3D::eye`](fanalor_render::render3d::Look3D::eye)): two cameras
/// of one world choose apart, so neither's choice unsettles the other's.
#[derive(Debug, Default)]
pub(super) struct LampEyes {
    eyes: HashMap<u64, Eye>,
}

#[derive(Debug, Default)]
struct Eye {
    choice: LampChoice3D,
    /// Whether it drew since the frame began.
    drew: bool,
}

impl LampEyes {
    /// Starts a frame: lets go of the eyes that drew none of the last — a
    /// camera turned off or despawned.
    pub fn begin_frame(&mut self) {
        self.eyes.retain(|_, eye| std::mem::take(&mut eye.drew));
    }

    /// [`Gathered3D::fit_lamps`] with the lights `eye` chose last.
    pub fn fit(
        &mut self,
        gathered: &mut Gathered3D,
        eye: u64,
        (view, resolution, tiles): (&View3D, u32, usize),
    ) -> usize {
        let eye = self.eyes.entry(eye).or_default();
        eye.drew = true;
        gathered.fit_lamps(view, resolution, tiles, &mut eye.choice)
    }
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;
    use fanalor_render::glam::{Affine3A, Vec3};
    use fanalor_scene::{lighting3d, LightShadows3D, PointLight3D, SceneId, Transform3D};

    use super::*;

    #[test]
    fn each_eye_keeps_its_own_lights_and_one_that_stops_drawing_is_forgotten() {
        let mut world = World::new();
        for x in [-2.0, 2.0] {
            let lamp = world.spawn();
            world.insert(lamp, SceneId::new());
            let at = Vec3::new(x, 0.0, -10.0);
            world.insert(lamp, Transform3D::from_translation(at));
            world.insert(
                lamp,
                PointLight3D {
                    shadows: Some(LightShadows3D::default()),
                    ..PointLight3D::default()
                },
            );
        }
        let mut eyes = LampEyes::default();
        // Room for one point light: which one each eye's view gives it to.
        let chosen = |eyes: &mut LampEyes, eye: u64, x: f32| {
            let at = Affine3A::from_translation(Vec3::new(x, 0.0, 0.0));
            let view = View3D::perspective(at, 1.5, 1.0, 0.1, None);
            let mut gathered = lighting3d::gather_for(&world, None, &view);
            assert_eq!(eyes.fit(&mut gathered, eye, (&view, 2048, 6)), 1);
            let lamps = gathered.lighting.lamp_shadows.expect("one casts");
            lamps.lights()[0].light
        };
        assert_eq!(chosen(&mut eyes, 1, -0.5), 0);
        assert_eq!(chosen(&mut eyes, 2, 0.5), 1);
        for _ in 0..3 {
            eyes.begin_frame();
            assert_eq!(
                chosen(&mut eyes, 1, 0.3),
                0,
                "kept, though the other is larger"
            );
            assert_eq!(chosen(&mut eyes, 2, -0.3), 1);
        }
        // The second draws nothing for a frame: it starts over.
        eyes.begin_frame();
        chosen(&mut eyes, 1, 0.3);
        eyes.begin_frame();
        assert_eq!(eyes.eyes.len(), 1);
        assert_eq!(chosen(&mut eyes, 2, -0.3), 0);
    }
}
