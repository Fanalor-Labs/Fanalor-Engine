//! A screen-space UI drawn into a texture of its own — a UI panel in the
//! 3D world (stage 179a) — left in straight alpha for the 3D pass to blend.

use super::{Layer, Renderer};
use crate::camera::screen_projection;
use crate::pass;
use crate::target::RenderTarget;
use crate::texture::Filter;

/// What drawing a UI into a texture keeps between draws: the picture it
/// is drawn into first, and the pass that makes it straight. Both made
/// with the first draw.
#[derive(Debug, Default)]
pub(super) struct UiTexture {
    /// The UI over nothing, premultiplied: as wide and as tall as the
    /// widest and tallest texture drawn yet, each drawn in its top-left
    /// corner, so panels of many sizes in a frame do not remake it.
    scratch: Option<RenderTarget>,
    /// Divides the alpha back out, into the texture, and gives the
    /// uncovered pixels their covered neighbours' colour.
    straight: Option<Straight>,
}

/// The straightening pass, for one output format.
#[derive(Debug)]
struct Straight {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl Renderer {
    /// Draws `ui` — geometry in `output`'s own pixels, y down, as the HUD
    /// is — into `output`, cleared transparent, and leaves the picture in
    /// straight alpha: colour as drawn, alpha as covered, what the 3D
    /// pass's blended surfaces sample.
    ///
    /// Drawn first into a picture of its own, over nothing with the HUD's
    /// blending, which multiplies colour by alpha; a second pass divides
    /// it back out into `output`, and gives each pixel nothing covers the
    /// colour of the covered ones around it, alpha left 0 — so a
    /// magnified texture's filtering blends an edge into its own colour,
    /// not into black (no dark fringe). `output` must be in the renderer's
    /// format, as a render texture is. Submitted before it returns, so the
    /// next call may draw another texture with its own projection.
    pub fn render_ui_texture(&mut self, output: &RenderTarget, ui: Layer<'_>) {
        let device = self.ctx.device().clone();
        let size = (output.width(), output.height());
        let scratch = match &mut self.ui_texture.scratch {
            Some(scratch) => {
                let (width, height) = (scratch.width(), scratch.height());
                scratch.resize(&device, width.max(size.0), height.max(size.1));
                scratch
            }
            empty => empty.insert(RenderTarget::new(
                &device,
                "ui-texture-scratch",
                self.ctx.format(),
                size.0,
                size.1,
                Filter::Nearest,
            )),
        };
        let straight = match &self.ui_texture.straight {
            Some(straight) if straight.format == output.format() => straight,
            _ => self
                .ui_texture
                .straight
                .insert(Straight::new(&device, output.format())),
        };
        // The scratch's own pixels, so `output`'s land 1:1 in its corner.
        self.ui_camera_binding.upload_matrix(
            self.ctx.queue(),
            screen_projection(scratch.width() as f32, scratch.height() as f32),
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui-texture-encoder"),
        });
        let scope = self.gpu_timer.begin(&mut encoder, "ui texture");
        // Nothing past `output`'s edges: the straight pass reads the
        // pixels around each, and would take an overflow's colour.
        pass::draw_mesh_batches_within(
            &mut encoder,
            scratch.view(),
            &self.flat_color,
            self.ui_camera_binding.bind_group(),
            (ui.mesh, ui.draws),
            wgpu::Color::TRANSPARENT,
            size,
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui-texture-straight"),
            layout: &straight.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(scratch.view()),
            }],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui-texture-straight"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output.view(),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&straight.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu_timer.end(&mut encoder, scope);
        self.gpu_timer.finish(&mut encoder);
        self.ctx.submit(encoder.finish());
        self.gpu_timer.submitted();
    }
}

impl Straight {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui-texture-straight"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let module =
            crate::shader::create_module(device, "ui-texture-straight", crate::shader::UI_STRAIGHT);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui-texture-straight"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui-texture-straight"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            format,
            layout,
            pipeline,
        }
    }
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    #[test]
    fn the_straightening_shader_validates_and_writes_as_webgl2_s_glsl() {
        let source = crate::shader::UI_STRAIGHT;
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
