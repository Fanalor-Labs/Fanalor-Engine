//! How many slots a surface's group 1 has for textures of its own: four,
//! as every material had, or eight for one naming more — so a material
//! with four or fewer binds, tracks and rebinds exactly what it did
//! (docs/decisions/d169-a-surface-material-has-eight-textures-of-its-own.md).

use wgpu::naga;

use super::compose::{CUSTOM_TEXTURES, MAX_CUSTOM_TEXTURES};
use super::layouts::{entries, SurfaceLayouts, CUSTOM_TEXTURE_BINDING};

/// The two sizes of group 1. Everything before the slots is the same in
/// both, and so are the first four: a shader reads its fourth texture at
/// one binding whichever it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum OwnSlots {
    /// [`CUSTOM_TEXTURES`]: the standard surface's, and any custom one's
    /// that names no more.
    Four,
    /// [`MAX_CUSTOM_TEXTURES`].
    Eight,
}

impl OwnSlots {
    /// The slots a composed surface shader needs: read off the bindings it
    /// declares, so two shaders of one text — one revision — always agree.
    pub fn of(module: &naga::Module) -> Self {
        let past_four = CUSTOM_TEXTURE_BINDING + CUSTOM_TEXTURES as u32;
        let more = module
            .global_variables
            .iter()
            .filter_map(|(_, global)| global.binding.as_ref())
            .any(|at| at.group == 1 && at.binding >= past_four);
        if more {
            Self::Eight
        } else {
            Self::Four
        }
    }

    /// How many textures it has room for.
    pub fn count(self) -> usize {
        match self {
            Self::Four => CUSTOM_TEXTURES,
            Self::Eight => MAX_CUSTOM_TEXTURES,
        }
    }

    /// How many of them are past [`CUSTOM_TEXTURES`].
    pub fn more(self) -> usize {
        self.count() - CUSTOM_TEXTURES
    }

    /// The layout of group 1 with these slots. The eight's is made here
    /// each time it is asked for — once a bank, once a material — rather
    /// than kept: layouts of the same entries are one layout to wgpu-core
    /// (it keeps a pool of them by their entries) and equivalent to WebGPU,
    /// so a bank's and a material's match.
    pub fn layout(self, device: &wgpu::Device, layouts: &SurfaceLayouts) -> wgpu::BindGroupLayout {
        match self {
            Self::Four => layouts.material.clone(),
            Self::Eight => device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("surface-material-8-layout"),
                entries: &entries::material(self),
            }),
        }
    }
}
