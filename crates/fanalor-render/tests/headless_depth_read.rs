//! What ambient occlusion stands on: a depth texture drawn by one pass and
//! read by the next as an unfilterable float through a nearest sampler, on
//! every backend. A `textureLoad` of it would do here, on Vulkan and on
//! native OpenGL alike, and read 0 on WebGL2 (`docs/api-notes/wgpu.md`), so
//! that is not what this pins: the browser's half is the web job's
//! `occlusion3d.mjs`.

use fanalor_render::render3d::DEPTH_FORMAT;
use fanalor_render::{read_rgba8, wgpu, Renderer};

const SIZE: u32 = 8;

/// The left half drawn at a depth, the right left at the clear; then each
/// pixel's depth, all but the last seven of its bits, into a colour.
const SHADER: &str = "
const DRAWN: f32 = 0.0123;

fn corner(index: u32) -> vec2<f32> {
    return vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 4.0 - 1.0;
}

@vertex
fn vs_depth(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let at = corner(index);
    return vec4<f32>(at.x, at.y, DRAWN, 1.0);
}

@fragment
fn fs_half(@builtin(position) at: vec4<f32>) {
    if at.x > 4.0 {
        discard;
    }
}

@group(0) @binding(0) var depth: texture_2d<f32>;
@group(0) @binding(1) var nearest: sampler;

@vertex
fn vs_full(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(corner(index), 0.0, 1.0);
}

@fragment
fn fs_read(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let bits = bitcast<u32>(textureSampleLevel(depth, nearest, at.xy / 8.0, 0.0).r) >> 7u;
    return vec4<f32>(vec3<f32>(vec3<u32>(bits >> 16u, bits >> 8u, bits) & vec3<u32>(255u)) / 255.0, 1.0);
}
";

#[test]
fn a_pass_reads_the_depth_the_one_before_it_drew() {
    let Some(renderer) = Renderer::headless(SIZE, SIZE) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let context = renderer.context();
    let (device, queue) = (context.device(), context.queue());
    let texture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("read"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    };
    let depth = texture(DEPTH_FORMAT, wgpu::TextureUsages::TEXTURE_BINDING);
    let colour = texture(
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::COPY_SRC,
    );
    let depth_view = depth.create_view(&Default::default());
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
        ],
    });
    let pipeline = |vertex, fragment, reads: bool| {
        let groups = [Some(&group_layout)];
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: if reads { &groups } else { &[] },
            immediate_size: 0,
        });
        let targets = [Some(wgpu::TextureFormat::Rgba8Unorm.into())];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: if reads { &targets } else { &[] },
            }),
            primitive: Default::default(),
            depth_stencil: (!reads).then(|| wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let draw = pipeline("vs_depth", "fs_half", false);
    let read = pipeline("vs_full", "fs_read", true);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(
                    &device.create_sampler(&Default::default()),
                ),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.5),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&draw);
        pass.draw(0..3, 0..1);
    }
    {
        let view = colour.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&read);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
    let pixels = read_rgba8(context, &colour, SIZE, SIZE).expect("the GPU hands the copy back");
    let info = device.adapter_info();
    for (at, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let bits = u32::from_be_bytes([0, pixel[0], pixel[1], pixel[2]]) << 7;
        let want: f32 = if at % 8 < 4 { 0.0123 } else { 0.5 };
        let got = f32::from_bits(bits);
        // OpenGL maps a depth to -1 to 1 on the way: seven digits of 1, and
        // the seven bits left out, sixteen parts in a million.
        assert!(
            (got - want).abs() < 2.0e-5 * want + 1.0e-7,
            "{at}: {got}, not {want} ({info:?})"
        );
    }
}
