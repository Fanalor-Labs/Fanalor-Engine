//! Every texture made again on a second device, as after a lost one
//! (decision d158): each under the handle it had, from its source — a file
//! read again, a render texture made again from its file, a generated
//! texture from the copy of its pixels — and the checker, marked broken,
//! where there is no source: a file gone, a model's image until it is
//! provided again. Each is then drawn on the second device through the
//! bind group the store holds for it, so one left on the lost device fails
//! (wgpu panics on an object of another device) and each draws its pixels.

use fanalor_assets::{AssetPath, Textures};
use fanalor_jobs::JobPool;
use fanalor_render::texture::DecodedImage;
use fanalor_render::wgpu;
use fanalor_testkit::{headless_device, read_texture, scratch_root, write_png, Rgba};

/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("valid")
}

/// A full-screen triangle sampling group 0's texture at the frame's
/// centre: what one bound through a store's bind group draws.
const SHADER: &str = "
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return textureSample(image, image_sampler, vec2<f32>(0.5, 0.5));
}
";

/// Draws textures on one device, one 4 x 4 frame each.
struct Painter {
    pipeline: wgpu::RenderPipeline,
    target: wgpu::Texture,
}

impl Painter {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("recreate-painter"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("recreate-painter"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("recreate-painter"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("recreate-painter-target"),
            size: wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self { pipeline, target }
    }

    /// The colour `textures` draws `handle` in, through its bind group.
    fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        textures: &Textures,
        handle: fanalor_assets::Handle<fanalor_render::texture::Texture>,
    ) -> Rgba {
        let view = self.target.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("recreate-painter"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, textures.bind_group(handle), &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        read_texture(device, queue, &self.target, 4, 4)[5]
    }
}

/// `pixel`'s colour, its alpha left out.
fn rgb(pixel: Rgba) -> [u8; 3] {
    [pixel.r, pixel.g, pixel.b]
}

#[test]
fn every_texture_comes_back_under_its_handle_on_a_new_device() {
    let (Some((device, queue)), Some((device2, queue2))) = (headless_device(), headless_device())
    else {
        assert!(
            std::env::var_os(REQUIRE_GPU).is_none(),
            "{REQUIRE_GPU} is set and there is no GPU adapter"
        );
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let root = scratch_root();
    write_png(&root, "hero.png", 4, 4);
    write_png(&root, "gone.png", 2, 2);
    std::fs::write(
        root.join("map.rendertexture.ron"),
        "(version: 1, width: 16, height: 8)",
    )
    .expect("writing the render texture file");

    let layout = fanalor_render::texture::bind_group_layout(&device);
    let mut textures = Textures::new(&device, &queue, &layout, &root);
    let hero = textures.load(&device, &queue, &path("hero.png"));
    let gone = textures.load(&device, &queue, &path("gone.png"));
    let missing = textures.load(&device, &queue, &path("missing.png"));
    let glyphs = textures.insert_generated(&device, &queue, "glyphs", &[0, 255, 0, 255], 1, 1);
    assert!(textures.replace(
        &device,
        &queue,
        glyphs,
        "glyphs",
        &[0, 255, 0, 255].repeat(6),
        2,
        3
    ));
    let image = DecodedImage {
        rgba: vec![0, 0, 255, 255],
        width: 1,
        height: 1,
    };
    let model_image = path("models/crate.glb#Image0");
    let provided = textures.provide(&device, &queue, &model_image, Ok(image.clone()));
    let map = textures.load(&device, &queue, &path("map.rendertexture.ron"));
    let count = textures.len();
    assert!(textures.is_broken(missing), "a missing file is the checker");
    assert!(!textures.is_broken(gone), "gone.png loaded before it went");

    std::fs::remove_file(root.join("gone.png")).expect("removing gone.png");
    device.destroy();
    let layout2 = fanalor_render::texture::bind_group_layout(&device2);
    let jobs = JobPool::new(2);
    let checkers = textures.recreate(&device2, &queue2, &layout2, &jobs);

    assert_eq!(
        checkers, 3,
        "gone.png, missing.png and the model's image are the checker"
    );
    assert_eq!(textures.len(), count, "no handle added or lost");
    assert_eq!(textures.by_path_handle(&path("hero.png")), Some(hero));
    assert_eq!(
        (textures.get(hero).width(), textures.get(hero).height()),
        (4, 4)
    );
    assert!(!textures.is_broken(hero), "hero.png read again");
    assert_eq!(
        (textures.get(glyphs).width(), textures.get(glyphs).height()),
        (2, 3),
        "the generated texture as last replaced"
    );
    assert!(textures.is_broken(gone), "a file gone is the checker now");
    assert!(textures.is_broken(missing));
    assert!(textures.is_broken(provided), "until its model provides it");
    let target = textures
        .render_texture(map)
        .expect("a render texture still");
    assert_eq!((target.picture.width(), target.picture.height()), (16, 8));

    // Each drawn on the new device through its bind group.
    let painter = Painter::new(&device2, &layout2);
    let draw = |textures: &Textures, handle| rgb(painter.draw(&device2, &queue2, textures, handle));
    assert_eq!(
        draw(&textures, hero),
        [255, 0, 0],
        "hero.png, red, read again"
    );
    assert_eq!(
        draw(&textures, glyphs),
        [0, 255, 0],
        "the generated glyphs, green"
    );
    for (handle, what) in [
        (gone, "gone.png"),
        (missing, "missing.png"),
        (provided, "the model's image"),
    ] {
        let colour = draw(&textures, handle);
        assert_ne!(colour, [255, 0, 0], "{what} draws the checker: {colour:?}");
        assert_ne!(colour, [0, 0, 255], "{what} draws the checker: {colour:?}");
    }
    draw(&textures, map);

    let again = textures.provide(&device2, &queue2, &model_image, Ok(image));
    assert_eq!(again, provided, "provided again under the same handle");
    assert!(!textures.is_broken(provided), "and real pixels again");
    assert_eq!(
        draw(&textures, provided),
        [0, 0, 255],
        "the model's image, blue"
    );
}
