//! What the ambient occlusion tests share: a corner of a floor and a wall,
//! drawn with it and without.

use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

use super::surface::{decode, WHITE};
use super::*;
use fanalor_render::render3d::{
    AmbientOcclusion3D, Decals3D, JointPalette3D, Overlay3D, ParticleDraws3D, ShadowCasters3D,
};

/// An ambient of a half and nothing else.
pub fn ambient() -> Lighting3D {
    Lighting3D {
        ambient: [0.5; 3],
        ..Lighting3D::DARK
    }
}

/// A floor at 0 and a wall at z 0 facing +Z, 10 metres each way: instances
/// of a [`square`] of 1.
pub fn corner() -> [Instance3D; 2] {
    [
        instance(Vec3::ZERO, Quat::from_rotation_x(-FRAC_PI_2), 10.0, WHITE),
        instance(Vec3::ZERO, Quat::IDENTITY, 10.0, WHITE),
    ]
}

/// From 4 metres before the wall and 1.5 up, straight at it, 60° high and
/// `aspect` across.
pub fn at_the_wall(aspect: f32) -> View3D {
    let eye = Affine3A::from_translation(Vec3::new(0.0, 1.5, 4.0));
    View3D::perspective(eye, 60f32.to_radians(), aspect, 0.1, None)
}

/// The light in a pixel of a picture, 0 to 1.
pub fn light(p: [u8; 4]) -> f32 {
    decode(p[1])
}

/// How far the two pictures' bytes are apart at most.
pub fn apart(a: &[[u8; 4]], b: &[[u8; 4]]) -> u8 {
    assert_eq!(a.len(), b.len());
    let bytes = a.as_flattened().iter().zip(b.as_flattened());
    bytes.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

/// What a picture is of.
#[derive(Clone)]
pub struct Shot<'a> {
    pub size: (u32, u32),
    pub view: View3D,
    pub lighting: Lighting3D,
    pub instances: &'a [Instance3D],
    pub draws: &'a [MeshDraw3D<'a>],
    pub particles: ParticleDraws3D<'a>,
    pub skins: &'a [JointPalette3D],
    pub decals: Decals3D<'a>,
}

impl Gpu {
    /// `shot` with the ambient occlusion `look`.
    pub fn occluded(&mut self, shot: &Shot<'_>, look: Option<AmbientOcclusion3D>) -> Vec<[u8; 4]> {
        self.renderer.set_ambient_occlusion(look);
        let (width, height) = shot.size;
        let format = self.renderer.context().format();
        let target = RenderTarget::new(&self.device, "ao", format, width, height, Filter::Linear);
        let scene = Scene3D {
            view: shot.view,
            instances: shot.instances,
            draws: shot.draws,
            particles: shot.particles,
            decals: shot.decals,
            clear: CLEAR,
            lighting: shot.lighting.clone(),
            time: 0.0,
            casters: ShadowCasters3D::NONE,
            environment: None,
            overlay: Overlay3D::NONE,
            skins: shot.skins,
        };
        self.renderer
            .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
        read_rgba8(self.renderer.context(), target.texture(), width, height)
            .expect("the GPU hands the copy back")
            .as_chunks::<4>()
            .0
            .to_vec()
    }
}

/// `instances` by `mesh` in `material`.
pub fn of<'a>(
    mesh: &'a Mesh3D,
    material: &'a SurfaceMaterial3D,
    instances: Range<u32>,
) -> MeshDraw3D<'a> {
    MeshDraw3D {
        mesh,
        material,
        instances,
        winding: Winding::CounterClockwise,
        skin: None,
    }
}
