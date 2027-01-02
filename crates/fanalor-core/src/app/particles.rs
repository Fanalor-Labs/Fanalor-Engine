//! Particle emitters, trails and decals, advanced with the frame.

use fanalor_scene::{decal3d, hierarchy, particles, particles3d};

use super::App;

impl App {
    /// Ages, moves and emits every emitter's particles, 2D and 3D, and
    /// despawns the one-shot emitters that have finished and the decals
    /// whose lifetime is over.
    ///
    /// Gated on the simulation switch, as animation is: particles are part
    /// of a world that is running, and an editor that is authoring shows the
    /// emitter, not a fountain playing under the cursor.
    pub(super) fn advance_particles(&mut self, delta: f32) {
        if !self.simulation.is_running() {
            return;
        }
        let gpu = self.gpu_particles_available();
        let mut finished = particles::advance(&mut self.world, delta, gpu);
        finished.extend(particles3d::advance(&mut self.world, delta));
        finished.extend(decal3d::advance(&mut self.world, delta));
        for entity in finished {
            if self.world.is_alive(entity) {
                hierarchy::despawn_recursive(&mut self.world, entity);
            }
        }
        // Trails are the same kind of thing — a picture of motion, made as
        // the world runs — and age with it.
        fanalor_scene::trail2d::advance(&mut self.world, delta);
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec2;
    use fanalor_scene::particles3d::{presets::Preset3D, Particle3D};
    use fanalor_scene::{ParticleEmitter2D, ParticleEmitter3D, Transform2D, Transform3D};

    use crate::app::App;

    #[test]
    fn a_finished_one_shot_emitter_is_despawned_by_the_loop() {
        let mut app = App::default().with_simulation();
        let entity = app.world.spawn();
        app.world
            .insert(entity, Transform2D::from_translation(Vec2::ZERO));
        let mut emitter = ParticleEmitter2D {
            emitting: false,
            one_shot: true,
            lifetime: (0.1, 0.1),
            ..ParticleEmitter2D::default()
        };
        emitter.burst(3);
        app.world.insert(entity, emitter);

        for _ in 0..30 {
            app.advance(1.0 / 60.0);
        }

        assert!(!app.world.is_alive(entity));
    }

    /// An app with a fire in it, run for half a second.
    fn with_a_fire() -> (App, fanalor_ecs::Entity) {
        let mut app = App::default().with_simulation();
        let entity = app.world.spawn();
        app.world.insert(entity, Transform3D::default());
        app.world.insert(entity, Preset3D::Fire.emitter());
        for _ in 0..30 {
            app.advance(1.0 / 60.0);
        }
        (app, entity)
    }

    fn particles(app: &App, entity: fanalor_ecs::Entity) -> Vec<Particle3D> {
        app.world
            .get::<ParticleEmitter3D>(entity)
            .expect("an emitter")
            .particles()
            .to_vec()
    }

    #[test]
    fn a_paused_game_s_3d_particles_stay_as_they_are() {
        let (mut app, fire) = with_a_fire();
        let burning = particles(&app, fire);
        assert!(burning.len() > 10, "{}", burning.len());
        app.set_simulating(false);
        for _ in 0..30 {
            app.advance(1.0 / 60.0);
        }
        assert_eq!(particles(&app, fire), burning);
        app.set_simulating(true);
        app.advance(1.0 / 60.0);
        assert_ne!(particles(&app, fire), burning);
    }

    #[test]
    fn a_finished_3d_one_shot_goes_with_what_is_under_it() {
        let (mut app, fire) = with_a_fire();
        if let Some(emitter) = app.world.get_mut::<ParticleEmitter3D>(fire) {
            emitter.one_shot = true;
            emitter.emitting = false;
        }
        for _ in 0..90 {
            app.advance(1.0 / 60.0);
        }
        assert!(!app.world.is_alive(fire));
    }

    #[test]
    fn particles_hold_still_while_the_world_is_not_running() {
        let mut app = App::default();
        let entity = app.world.spawn();
        app.world.insert(entity, Transform2D::default());
        app.world.insert(entity, ParticleEmitter2D::default());
        app.advance(0.5);
        let alive = app
            .world
            .get::<ParticleEmitter2D>(entity)
            .map(ParticleEmitter2D::alive);
        assert_eq!(alive, Some(0));
    }
}
