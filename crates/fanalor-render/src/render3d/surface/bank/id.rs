//! The ID pass's bank: the same variants, drawn into the editor's pick
//! and outline targets against the shadow frame's layout.

use std::collections::{HashMap, HashSet};

use super::super::key::SurfacePass;
use super::super::layouts::SurfaceLayouts;
use super::super::shader::SurfaceShader;
use super::SurfaceBank;

impl SurfaceBank {
    /// A bank of the ID pass's pipelines ([`SurfacePass::Id`]), drawing
    /// ids and depth into `format` — the pick's
    /// [`PICK_FORMAT`](crate::render3d::PICK_FORMAT) or the outline's
    /// [`MASK_FORMAT`](crate::render3d::MASK_FORMAT) — against `layouts`'
    /// shadow frame: a frame uniform alone, which is all a cut-out's
    /// `surface()` may read beside its material.
    pub fn id(
        device: &wgpu::Device,
        layouts: &SurfaceLayouts,
        format: wgpu::TextureFormat,
    ) -> Self {
        Self {
            pass: SurfacePass::Id,
            layouts: super::layouts::PipelineLayouts::new(
                device,
                "surface-3d-id",
                &layouts.shadow_frame,
                layouts,
            ),
            format,
            samples: 1,
            standard: SurfaceShader::standard(),
            modules: HashMap::new(),
            pipelines: HashMap::new(),
            broken: HashSet::new(),
        }
    }
}
