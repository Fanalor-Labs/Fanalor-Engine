//! What draws particles into the 3D pass: a pipeline a blend, the
//! instances and the light, kept from frame to frame.

use super::light::ParticleLight;
use super::{ParticleBlend3D, ParticleDraw3D, ParticleInstance3D};
use crate::render3d::depth::{DEPTH_COMPARE, DEPTH_FORMAT};
use crate::render3d::hdr::Hdr3D;
use crate::render3d::instance_buffer::upload_instances;
use crate::render3d::scene::Scene3D;
use crate::render3d::surface::SurfaceLayouts;

/// A quad's corners, two triangles, made in the vertex stage.
const VERTICES: u32 = 6;

/// Light added to what is there. Alpha goes over, as it does in every
/// other draw: an opaque picture stays opaque, and a transparent one
/// covers where the light falls. Both sums are the same in any order.
const ADDITIVE: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent::OVER,
};

/// Draws a scene's particles: made the first time a scene has any.
#[derive(Debug)]
pub(in crate::render3d) struct ParticlePipeline {
    alpha: wgpu::RenderPipeline,
    additive: wgpu::RenderPipeline,
    light: wgpu::Buffer,
    light_group: wgpu::BindGroup,
    instances: Option<wgpu::Buffer>,
}

impl ParticlePipeline {
    /// The pipelines into targets of `hdr`'s format and samples.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts, hdr: Hdr3D) -> Self {
        let module =
            crate::shader::create_module(device, "particles-3d", crate::shader::PARTICLES_3D);
        // Alike in every entry, so what a renderer's textures and a
        // `ParticlePicture3D` are bound against binds here.
        let picture_layout = crate::texture::bind_group_layout(device);
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle-light-3d-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let light = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle-light-3d"),
            size: size_of::<ParticleLight>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let light_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particle-light-3d"),
            layout: &light_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: light.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particles-3d-layout"),
            bind_group_layouts: &[
                Some(&layouts.frame),
                Some(&picture_layout),
                Some(&light_layout),
            ],
            immediate_size: 0,
        });
        let build = |label, entry, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_particle"),
                    compilation_options: Default::default(),
                    buffers: &[Some(ParticleInstance3D::layout())],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr.format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                // Both sides: one lying on the ground is seen from below too.
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(DEPTH_COMPARE),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: hdr.samples,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            alpha: build(
                "particles-3d-alpha",
                "fs_alpha",
                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            ),
            additive: build("particles-3d-additive", "fs_additive", ADDITIVE),
            light,
            light_group,
            instances: None,
        }
    }

    /// Uploads `scene`'s particles and what lights them.
    pub fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene3D<'_>) {
        let light = ParticleLight::new(&scene.lighting);
        queue.write_buffer(&self.light, 0, bytemuck::bytes_of(&light));
        upload_instances(
            "particles-3d",
            device,
            queue,
            &mut self.instances,
            scene.particles.instances,
        );
    }

    /// Records `draw` into `pass`, the frame's group 0 bound: groups 1 and
    /// 2, the pipeline and vertex buffer 0 are its own after it. `count`
    /// is how many particles [`write`](Self::write) uploaded: a draw past
    /// them is said and skipped (a draw list bug).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, draw: &ParticleDraw3D<'_>, count: u32) {
        let range = &draw.instances;
        if range.start >= range.end {
            return;
        }
        let Some(instances) = self.instances.as_ref().filter(|_| range.end <= count) else {
            log::error!(
                "a particle draw names instances {range:?} of {count}; skipped (a draw list bug)"
            );
            return;
        };
        let stride = size_of::<ParticleInstance3D>() as wgpu::BufferAddress;
        pass.set_pipeline(match draw.blend {
            ParticleBlend3D::Alpha => &self.alpha,
            ParticleBlend3D::Additive => &self.additive,
        });
        pass.set_bind_group(1, draw.texture, &[]);
        pass.set_bind_group(2, &self.light_group, &[]);
        // Bound at the first particle rather than drawn with a first
        // instance: the same on every backend, WebGL2 included.
        pass.set_vertex_buffer(
            0,
            instances.slice(u64::from(range.start) * stride..u64::from(range.end) * stride),
        );
        pass.draw(0..VERTICES, 0..range.end - range.start);
    }
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    #[test]
    fn the_shader_validates_and_writes_as_webgl2_s_glsl() {
        let source = crate::shader::PARTICLES_3D;
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        crate::shader_check::webgl2(&module, &info).expect("WebGL2 runs it");
    }
}
