//! Footprints: a decal left where each foot comes down (`tick.decal`),
//! which fades by itself. The project's `decal_limit` says how many there
//! are at once (`default.render.ron`).

use fanalor_assets::AssetPath;
use fanalor_core::Tick;
use fanalor_render::glam::Vec3;
use fanalor_scene::Decal3D;

use crate::layers::SCENERY;
use crate::steps::Step;

/// A boot's print, its toe at the top.
pub const PICTURE: &str = "textures/footprint.png";

/// How long a print lasts, seconds, and how many of them it fades for.
pub const LIFETIME: f32 = 20.0;
/// See [`LIFETIME`].
pub const FADE_OUT: f32 = 8.0;

/// Its box, metres: across, deep enough for the tower's slopes, along.
const SIZE: Vec3 = Vec3::new(0.15, 0.2, 0.32);

/// A print, before it is left anywhere: trodden darker than the ground.
pub fn print() -> Decal3D {
    let picture = AssetPath::new(PICTURE).expect("the picture's path is valid");
    Decal3D {
        color: [0.05, 0.035, 0.02],
        opacity: 0.6,
        // Not on the boots that leave it.
        layers: SCENERY,
        lifetime: Some(LIFETIME),
        fade_out: FADE_OUT,
        ..Decal3D::picture(picture, SIZE)
    }
}

/// Leaves a print for each of `steps`, its toe the way the player faces.
pub fn leave(tick: &mut Tick<'_>, steps: &[Step]) {
    for step in steps {
        let at = Decal3D::lying(step.ground.point, step.ground.normal, step.toward);
        tick.decal(print(), at);
    }
}
