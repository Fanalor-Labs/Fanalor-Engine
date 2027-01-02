//! The atlas on the GPU: the texture, and what draws pictures into its
//! cells.

use super::super::Decals3D;
use super::{Cell, Cells};
use crate::texture::Texture;

/// sRGB, as every picture is stored: a dark colour keeps its steps, and the
/// filter blends light.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// What tells a picture apart: the view it is read through, another once
/// its file is read again or its smaller levels are in, with what goes
/// with that view.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    view: wgpu::TextureView,
    /// How many levels the view has.
    levels: u32,
    /// Whether its pixels change without its view doing so.
    live: bool,
}

/// The decals' pictures, drawn together.
#[derive(Debug)]
pub(in super::super) struct Atlas {
    cells: Cells<Key>,
    /// The whole of it, read by the lit surface, and each level alone,
    /// drawn into.
    views: Option<(wgpu::TextureView, Vec<wgpu::TextureView>)>,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

fn key_of(texture: &Texture) -> Key {
    Key {
        view: texture.view_for(Decals3D::READ_AS).clone(),
        levels: texture.level_count_for(Decals3D::READ_AS),
        live: texture.is_drawn_into(),
    }
}

impl Atlas {
    /// An atlas with nothing in it.
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("decal-atlas-3d"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    // Blended by the shader, a texel at a time.
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let module =
            crate::shader::create_module(device, "decal-atlas-3d", crate::shader::DECAL_ATLAS_3D);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("decal-atlas-3d"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("decal-atlas-3d"),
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
                targets: &[Some(FORMAT.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            cells: Cells::default(),
            views: None,
            pipeline,
            layout,
        }
    }

    /// Puts `pictures` in, drawing those that are new, moved or a camera's
    /// into `encoder`; whether the texture is another than before.
    pub fn show(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pictures: &[&Texture],
    ) -> bool {
        let before = self.cells.side();
        let sizes = pictures
            .iter()
            .map(|t| (key_of(t), (t.width(), t.height())));
        self.cells.show(sizes);
        let remade = self.cells.side() != before;
        if remade {
            self.views = Some(make(device, self.cells.side()));
        }
        let drawn = self.cells.take_stale(|key| key.live);
        if let Some((_, levels)) = self.views.as_ref().filter(|_| !drawn.is_empty()) {
            self.draw(device, encoder, levels, &drawn);
        }
        remade
    }

    /// Draws each of `drawn` into every level of its cell.
    fn draw(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        levels: &[wgpu::TextureView],
        drawn: &[(Key, Cell)],
    ) {
        let groups: Vec<wgpu::BindGroup> = drawn
            .iter()
            .map(|(key, _)| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("decal-atlas-3d"),
                    layout: &self.layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&key.view),
                    }],
                })
            })
            .collect();
        for (level, view) in levels.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("decal-atlas-3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            for (group, (key, cell)) in groups.iter().zip(drawn) {
                let [x, y, side] = [cell.x, cell.y, cell.side].map(|texels| texels >> level);
                // Past its last level, which is one texel.
                if side == 0 {
                    continue;
                }
                pass.set_viewport(x as f32, y as f32, side as f32, side as f32, 0.0, 1.0);
                pass.set_scissor_rect(x, y, side, side);
                pass.set_bind_group(0, group, &[]);
                // Its last level, as the vertex stage reads it.
                let first = 3 * (key.levels - 1);
                pass.draw(first..first + 3, 0..1);
            }
        }
    }

    /// Where `texture`'s picture is.
    pub fn cell(&self, texture: &Texture) -> Option<Cell> {
        self.cells.cell(&key_of(texture))
    }

    /// The atlas' side, in texels.
    pub fn side(&self) -> u32 {
        self.cells.side()
    }

    /// The atlas as the lit surface reads it; `None` before its first
    /// picture.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.views.as_ref().map(|(whole, _)| whole)
    }
}

/// An atlas `side` across: all of it, then each level down to the one where
/// its largest cell is a texel.
fn make(device: &wgpu::Device, side: u32) -> (wgpu::TextureView, Vec<wgpu::TextureView>) {
    let count = side.ilog2();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("decal-atlas-3d"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: count + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let levels = (0..=count).map(|level| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("decal-atlas-3d-level"),
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    });
    let levels = levels.collect();
    (texture.create_view(&Default::default()), levels)
}
