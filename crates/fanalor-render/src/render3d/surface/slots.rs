//! Which of a surface's own slots hold layers: whether a shader reads each
//! as a `texture_2d` or a `texture_2d_array` is part of group 1's layout,
//! and so of a pipeline's
//! (docs/decisions/189-a-materials-texture-may-hold-layers.md).

use wgpu::naga;

use super::compose::CUSTOM_TEXTURES;
use super::layouts::{entries, SurfaceLayouts, CUSTOM_TEXTURE_BINDING};

/// For each of a surface's [`CUSTOM_TEXTURES`] slots, whether it holds
/// layers. The standard surface's holds none, nor does a slot a shader does
/// not name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(super) struct OwnSlots([bool; CUSTOM_TEXTURES]);

impl OwnSlots {
    /// Every slot one picture: the standard surface's.
    pub const PICTURES: Self = Self([false; CUSTOM_TEXTURES]);

    /// Those of a composed surface shader: read off the bindings it
    /// declares, so two shaders of one text — one revision — always agree.
    pub fn of(module: &naga::Module) -> Self {
        let mut slots = Self::PICTURES;
        for (_, global) in module.global_variables.iter() {
            let at = global.binding.as_ref().filter(|at| at.group == 1);
            let slot = at
                .and_then(|at| at.binding.checked_sub(CUSTOM_TEXTURE_BINDING))
                .and_then(|slot| slots.0.get_mut(slot as usize));
            if let Some(layered) = slot {
                *layered = matches!(
                    module.types[global.ty].inner,
                    naga::TypeInner::Image { arrayed: true, .. }
                );
            }
        }
        slots
    }

    /// Whether slot `slot` holds layers.
    pub fn is_layered(self, slot: usize) -> bool {
        self.0.get(slot).copied().unwrap_or_default()
    }

    /// The layout of group 1 with these slots. One with layers is made here
    /// each time it is asked for — once a bank, once a material — rather
    /// than kept: layouts of the same entries are one layout to wgpu-core
    /// (it keeps a pool of them by their entries) and equivalent to WebGPU,
    /// so a bank's and a material's match.
    pub fn layout(self, device: &wgpu::Device, layouts: &SurfaceLayouts) -> wgpu::BindGroupLayout {
        if self == Self::PICTURES {
            return layouts.material.clone();
        }
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surface-material-layers-layout"),
            entries: &entries::material(self),
        })
    }
}

#[cfg(test)]
impl OwnSlots {
    /// The first `layered` slots with layers, the rest without.
    pub fn first(layered: usize) -> Self {
        Self(std::array::from_fn(|slot| slot < layered))
    }
}
