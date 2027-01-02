//! The bank of the depth drawn before the main pass: the same variants
//! against the same layouts, so whatever a cut-out's `surface()` reads in the
//! one it reads in the other.

use std::collections::{HashMap, HashSet};

use super::super::key::SurfacePass;
use super::super::layouts::SurfaceLayouts;
use super::super::shader::SurfaceShader;
use super::SurfaceBank;

impl SurfaceBank {
    /// A bank of pipelines drawing the camera's depth alone
    /// ([`SurfacePass::Depth`]) against `layouts`' frame, the main pass's.
    pub(in crate::render3d) fn depth(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        Self {
            pass: SurfacePass::Depth,
            layouts: super::layouts::PipelineLayouts::new(
                device,
                "surface-3d-depth",
                &layouts.frame,
                layouts,
            ),
            format: crate::render3d::depth::DEPTH_FORMAT,
            samples: 1,
            standard: SurfaceShader::standard(),
            modules: HashMap::new(),
            pipelines: HashMap::new(),
            broken: HashSet::new(),
        }
    }
}
