//! The shadow pass's bank: the same variants, drawn into a cascade's
//! depth against the shadow frame's layout.

use std::collections::{HashMap, HashSet};

use super::super::key::SurfacePass;
use super::super::layouts::SurfaceLayouts;
use super::super::shader::SurfaceShader;
use super::SurfaceBank;

impl SurfaceBank {
    /// A bank of the shadow pass's pipelines ([`SurfacePass::Shadow`]),
    /// drawing a cascade's depth against `layouts`' shadow frame.
    pub fn shadow(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        Self {
            pass: SurfacePass::Shadow,
            layouts: super::layouts::PipelineLayouts::new(
                device,
                "surface-3d-shadow",
                &layouts.shadow_frame,
                layouts,
            ),
            format: crate::render3d::shadow::SHADOW_FORMAT,
            samples: 1,
            standard: SurfaceShader::standard(),
            modules: HashMap::new(),
            pipelines: HashMap::new(),
            broken: HashSet::new(),
        }
    }
}
