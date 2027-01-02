//! How good the 3D picture is, as the player picks it: three levels, what
//! each platform starts at, and [`Graphics`], by which a game reads and sets
//! the one it is drawn at. What a level draws is the project's to say
//! ([`RenderSettings::at`](crate::RenderSettings::at)).

use fanalor_ecs::World;
use fanalor_scene::Camera3D;

mod platform;

/// A level of the 3D picture's quality. What each draws is
/// `default.render.ron`'s ([`QualityLevels`](crate::QualityLevels)).
///
/// Ordered: a level is less than one that looks better.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum GraphicsQuality {
    /// What a phone draws until its player picks another.
    Low,
    /// What a browser on a computer draws until its player picks another.
    Medium,
    /// The project's own settings, as `default.render.ron` has them: what
    /// a computer draws until its player picks another.
    High,
}

/// The platform's: [`of_platform`](GraphicsQuality::of_platform).
impl Default for GraphicsQuality {
    fn default() -> Self {
        Self::of_platform()
    }
}

impl GraphicsQuality {
    /// Every level, the least first: what an options screen lists.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// The level this platform starts at: [`Low`](Self::Low) on a phone or a
    /// tablet, in its browser too, [`Medium`](Self::Medium) in a computer's
    /// browser and [`High`](Self::High) on a computer.
    pub fn of_platform() -> Self {
        platform::quality()
    }
}

/// The quality the game's 3D is drawn at: `tick.graphics`.
///
/// It starts at the platform's. A game's own options screen sets the one
/// its player picks, and keeps it in
/// [`Settings::quality`](crate::options::Settings::quality);
/// [`OptionsScreen`](crate::options::OptionsScreen) does both.
#[derive(Debug, Default)]
pub struct Graphics {
    platform: GraphicsQuality,
    set: Option<GraphicsQuality>,
    draws_3d: bool,
}

impl Graphics {
    /// The level 3D is drawn at: the one last set, else the platform's.
    pub fn quality(&self) -> GraphicsQuality {
        self.set.unwrap_or(self.platform)
    }

    /// Draws 3D at `quality`, from the frame whose tick sets it on, with no
    /// restart. Nothing is kept: [`Settings`](crate::options::Settings)
    /// keeps what a player chose.
    ///
    /// The decals [`Tick::decal`](crate::Tick::decal) left past the level's
    /// limit go, the oldest first, and a higher level does not bring them
    /// back.
    pub fn set_quality(&mut self, quality: GraphicsQuality) {
        self.set = Some(quality);
    }

    /// Whether a quality would show: the world has had a
    /// [`Camera3D`] in this run. A 2D game draws the same at every level.
    pub fn draws_3d(&self) -> bool {
        self.draws_3d
    }

    /// Remembers whether `world` draws in 3D: called before each tick.
    pub(crate) fn look_at(&mut self, world: &World) {
        self.draws_3d |= world
            .components::<Camera3D>()
            .is_some_and(|cameras| !cameras.is_empty());
    }

    /// The editor's Stop: the platform's level again, and no camera seen.
    pub(crate) fn end_session(&mut self) {
        self.set = None;
        self.draws_3d = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_starts_high_and_a_set_level_stands_until_the_session_ends() {
        let mut graphics = Graphics::default();
        // No browser and no phone runs this test.
        assert_eq!(graphics.quality(), GraphicsQuality::High);
        graphics.set_quality(GraphicsQuality::Low);
        assert_eq!(graphics.quality(), GraphicsQuality::Low);
        graphics.end_session();
        assert_eq!(graphics.quality(), GraphicsQuality::High);
    }

    #[test]
    fn a_world_with_a_3d_camera_once_draws_3d_for_the_run() {
        let mut graphics = Graphics::default();
        let mut world = World::new();
        graphics.look_at(&world);
        assert!(!graphics.draws_3d());
        let camera = world.spawn();
        world.insert(camera, Camera3D::default());
        graphics.look_at(&world);
        world.despawn(camera);
        graphics.look_at(&world);
        assert!(graphics.draws_3d(), "a menu between two levels");
    }
}
