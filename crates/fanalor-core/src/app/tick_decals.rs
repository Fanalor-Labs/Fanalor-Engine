//! Decals a game leaves as it runs, and how many the project lets stand.

use std::path::Path;

use fanalor_ecs::Entity;
use fanalor_scene::{decal3d, Decal3D, Transform3D};

use super::draw::render_settings::{read_render_settings, RenderSettings};
use super::{App, Tick};

/// How many decals [`Tick::decal`] has stand at once: `default.render.ron`'s
/// `decal_limit`.
#[derive(Debug, Clone, Copy)]
pub(super) struct DecalLimit(usize);

impl Default for DecalLimit {
    fn default() -> Self {
        Self(RenderSettings::default().decal_limit as usize)
    }
}

impl Tick<'_> {
    /// Leaves `decal` at `at`: a shot's hole, a step's print —
    /// [`Decal3D::lying`] places one where a ray hit. It stays until its
    /// `lifetime` is over, the game despawns it, or the project's
    /// `decal_limit` (256 by default) of those left so makes the oldest of
    /// them go; one placed in a scene or spawned otherwise never goes for
    /// it. `None` with a limit of 0, which leaves none.
    ///
    /// Left in this world alone: a server's reaches its clients only with
    /// a `Replicated` and a `SceneId` of its own, so a game more often sends
    /// what happened and has each side leave its own.
    pub fn decal(&mut self, decal: Decal3D, at: Transform3D) -> Option<Entity> {
        decal3d::leave(self.world, decal, at, self.decal_limit.0)
    }
}

impl App {
    /// Reads `decal_limit` from the render settings under `root`.
    pub(super) fn load_decal_limit(&mut self, root: &Path) {
        self.decal_limit = DecalLimit(read_render_settings(root).decal_limit as usize);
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
