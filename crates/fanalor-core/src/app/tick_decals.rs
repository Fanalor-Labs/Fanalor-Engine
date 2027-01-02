//! Decals a game leaves as it runs, and how many the project lets stand.

use std::path::Path;

use fanalor_ecs::Entity;
use fanalor_scene::{decal3d, Decal3D, Transform3D};

use super::draw::render_settings::{read_render_settings, RenderSettings};
use super::{App, Tick};
use crate::graphics::GraphicsQuality;

/// How many decals [`Tick::decal`] has stand at once: `default.render.ron`'s
/// `decal_limit`, at each quality.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct DecalLimit {
    settings: RenderSettings,
    /// What those standing were last held to.
    held_to: Option<usize>,
}

impl DecalLimit {
    fn at(&self, quality: GraphicsQuality) -> usize {
        self.settings.at(quality).decal_limit as usize
    }
}

impl Tick<'_> {
    /// Leaves `decal` at `at`: a shot's hole, a step's print —
    /// [`Decal3D::lying`] places one where a ray hit. It stays until its
    /// `lifetime` is over, the game despawns it, or the project's
    /// `decal_limit` (256 by default, 64 at the lowest
    /// [quality](crate::GraphicsQuality)) of those left so makes the oldest
    /// of them go; one placed in a scene or spawned otherwise never goes for
    /// it. `None` with a limit of 0, which leaves none.
    ///
    /// Left in this world alone: a server's reaches its clients only with
    /// a `Replicated` and a `SceneId` of its own, so a game more often sends
    /// what happened and has each side leave its own.
    pub fn decal(&mut self, decal: Decal3D, at: Transform3D) -> Option<Entity> {
        decal3d::leave(
            self.world,
            decal,
            at,
            self.decal_limit.at(self.graphics.quality()),
        )
    }
}

impl App {
    /// Reads `decal_limit` from the render settings under `root`.
    pub(super) fn load_decal_limit(&mut self, root: &Path) {
        self.decal_limit.settings = read_render_settings(root);
    }

    /// Lets go of the decals past a limit lower than it was: a lower
    /// quality picked, or the file changed.
    pub(super) fn hold_decals(&mut self, quality: GraphicsQuality) {
        let limit = self.decal_limit.at(quality);
        if self.decal_limit.held_to != Some(limit) {
            self.decal_limit.held_to = Some(limit);
            decal3d::hold_to(&mut self.world, limit);
        }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;
    use fanalor_render::glam::Vec3;
    use fanalor_scene::{DecalMark3D, Parent, SceneId};

    use super::super::draw::render_settings::DEFAULT_RENDER_SETTINGS;
    use super::*;
    use crate::app::headless::Headless;
    use crate::WindowConfig;

    /// How many decals `world` holds.
    fn standing(world: &World) -> usize {
        world.query::<Decal3D>().count()
    }

    #[test]
    fn a_tick_leaves_as_many_as_the_project_says_and_never_drops_a_placed_one() {
        let root = fanalor_testkit::scratch_root();
        std::fs::write(
            root.join(DEFAULT_RENDER_SETTINGS),
            "(version: 1, decal_limit: 3)",
        )
        .expect("written");
        let mut app = App::new(WindowConfig::default())
            .with_asset_root(root.to_path_buf())
            .with_update(|tick| {
                let at = Transform3D::from_translation(Vec3::X);
                tick.decal(Decal3D::disc(1.0), at).expect("left");
            });
        let placed = app.world.spawn();
        app.world.insert(placed, Decal3D::default());
        let mut app = Headless::new(app);
        for frame in 1..=6 {
            app.step(1, 0.1);
            assert_eq!(
                standing(app.world()),
                1 + frame.min(3) as usize,
                "frame {frame}"
            );
        }
        assert!(app.world().is_alive(placed));
    }

    /// How many decals a lower quality, a higher one and a file changed
    /// under it leave standing.
    #[test]
    fn a_lower_quality_lets_the_oldest_go_at_once_and_a_higher_brings_none_back() {
        let root = fanalor_testkit::scratch_root();
        let write = |settings: &str| {
            std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), settings).expect("written");
        };
        write("(version: 1, decal_limit: 6, quality: (low: (decal_limit: 2)))");
        let left = std::rc::Rc::new(std::cell::Cell::new(0));
        let counted = left.clone();
        let app = App::new(WindowConfig::default())
            .with_asset_root(root.to_path_buf())
            .with_update(move |tick| {
                if counted.get() < 6 {
                    let at = Transform3D::from_translation(Vec3::X * counted.get() as f32);
                    tick.decal(Decal3D::disc(1.0), at).expect("left");
                    counted.set(counted.get() + 1);
                }
            });
        let mut app = Headless::new(app);
        app.graphics_mut().set_quality(GraphicsQuality::High);
        app.step(8, 0.1);
        assert_eq!(standing(app.world()), 6);

        app.graphics_mut().set_quality(GraphicsQuality::Low);
        app.step(1, 0.1);
        let places: Vec<f32> = app
            .world()
            .query::<Decal3D>()
            .filter_map(|(e, _)| app.world().get::<Transform3D>(e))
            .map(|at| at.translation.x)
            .collect();
        assert_eq!(places.len(), 2);
        assert!(places.contains(&4.0) && places.contains(&5.0), "{places:?}");

        app.graphics_mut().set_quality(GraphicsQuality::High);
        app.step(1, 0.1);
        assert_eq!(standing(app.world()), 2, "gone for good");
        left.set(2);
        app.step(8, 0.1);
        assert_eq!(standing(app.world()), 6, "room for more again");

        write("(version: 1, decal_limit: 3)");
        app.app_mut().load_decal_limit(&root);
        app.step(1, 0.1);
        assert_eq!(standing(app.world()), 3, "the file's new limit at once");
    }

    #[test]
    fn one_whose_lifetime_is_over_goes_with_what_is_under_it() {
        let mut app = App::new(WindowConfig::default());
        app.set_simulating(true);
        let print = app.world.spawn();
        let decal = Decal3D {
            mark: DecalMark3D::Ring { width: 0.1 },
            lifetime: Some(0.5),
            ..Decal3D::default()
        };
        app.world.insert(print, decal);
        let id = SceneId::new();
        app.world.insert(print, id);
        let child = app.world.spawn();
        app.world.insert(child, Parent::resolved(id, print));
        app.advance_particles(0.25);
        assert!(app.world.is_alive(print));
        app.set_simulating(false);
        app.advance_particles(1.0);
        assert!(app.world.is_alive(print), "not while the scene is authored");
        app.set_simulating(true);
        app.advance_particles(0.25);
        assert!(!app.world.is_alive(print) && !app.world.is_alive(child));
    }
}
