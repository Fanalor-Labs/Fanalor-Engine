//! The egui backend made again on a second device, as after a lost one
//! (decision d158): egui's own textures — the font atlas — come back from
//! the backend's CPU copy, patches included, since egui never sends them
//! again; a registered view's id stays reserved and draws once pointed at
//! a view on the new device.

use epaint::textures::{TextureOptions, TexturesDelta};
use epaint::{
    pos2, ClippedPrimitive, Color32, ColorImage, ImageDelta, Mesh, Primitive, Rect, TextureId,
    Vertex,
};
use fanalor_render::egui_backend::{EguiBackend, ScreenDescriptor};
use fanalor_render::target::RenderTarget;
use fanalor_render::{wgpu, Filter, Texture};
use fanalor_testkit::{headless_device, read_texture, Rgba};

const SIZE: u32 = 32;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const SCREEN: ScreenDescriptor = ScreenDescriptor {
    width: SIZE,
    height: SIZE,
    pixels_per_point: 1.0,
};

/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

fn full_screen() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(SIZE as f32, SIZE as f32))
}

/// One quad over the whole target, textured by `id`.
fn covering(id: TextureId) -> Vec<ClippedPrimitive> {
    let vertex = |x: f32, y: f32, u: f32, v: f32| Vertex {
        pos: pos2(x, y),
        uv: pos2(u, v),
        color: Color32::WHITE,
    };
    let s = SIZE as f32;
    vec![ClippedPrimitive {
        clip_rect: full_screen(),
        primitive: Primitive::Mesh(Mesh {
            indices: vec![0, 1, 2, 0, 2, 3],
            vertices: vec![
                vertex(0.0, 0.0, 0.0, 0.0),
                vertex(0.0, s, 0.0, 1.0),
                vertex(s, s, 1.0, 1.0),
                vertex(s, 0.0, 1.0, 0.0),
            ],
            texture_id: id,
        }),
    }]
}

fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    backend: &mut EguiBackend,
    primitives: &[ClippedPrimitive],
    delta: &TexturesDelta,
) -> Vec<Rgba> {
    let target = RenderTarget::new(device, "egui-recreate", FORMAT, SIZE, SIZE, Filter::Nearest);
    backend.prepare(device, queue, primitives, delta, SCREEN);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui-recreate-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.view(),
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
        backend.render(&mut pass);
    }
    queue.submit(Some(encoder.finish()));
    read_texture(device, queue, target.texture(), SIZE, SIZE)
}

/// How many pixels are mostly `channel` (0 red, 1 green, 2 blue).
fn count(pixels: &[Rgba], channel: usize) -> usize {
    pixels
        .iter()
        .filter(|p| {
            let c = [p.r, p.g, p.b];
            c[channel] > 200 && c.iter().enumerate().all(|(i, v)| i == channel || *v < 60)
        })
        .count()
}

#[test]
fn egui_textures_and_their_patches_come_back_on_a_new_device() {
    let (Some((device, queue)), Some((device2, queue2))) = (headless_device(), headless_device())
    else {
        assert!(
            std::env::var_os(REQUIRE_GPU).is_none(),
            "{REQUIRE_GPU} is set and there is no GPU adapter"
        );
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut backend = EguiBackend::new(&device, FORMAT);
    let id = TextureId::Managed(0);
    let primitives = covering(id);
    let whole = TexturesDelta {
        set: vec![(
            id,
            ImageDelta::full(
                ColorImage::filled([2, 2], Color32::from_rgb(255, 0, 0)),
                TextureOptions::NEAREST,
            ),
        )],
        free: Vec::new(),
    };
    draw(&device, &queue, &mut backend, &primitives, &whole);
    let patch = TexturesDelta {
        set: vec![(
            id,
            ImageDelta::partial(
                [1, 1],
                ColorImage::filled([1, 1], Color32::from_rgb(0, 255, 0)),
                TextureOptions::NEAREST,
            ),
        )],
        free: Vec::new(),
    };
    let before = draw(&device, &queue, &mut backend, &primitives, &patch);
    let quadrant = (SIZE / 2 * SIZE / 2) as usize;
    assert_eq!(count(&before, 1), quadrant, "the patch: one quadrant green");
    assert_eq!(count(&before, 0), 3 * quadrant, "the rest red");

    // The first device is let go; egui sends nothing more.
    device.destroy();
    backend.recreate(&device2, &queue2, FORMAT);
    let after = draw(
        &device2,
        &queue2,
        &mut backend,
        &primitives,
        &TexturesDelta::default(),
    );
    assert_eq!(after, before, "the same 1024 pixels on the new device");
}

#[test]
fn a_registered_id_stays_and_draws_once_pointed_again() {
    let (Some((device, queue)), Some((device2, queue2))) = (headless_device(), headless_device())
    else {
        assert!(
            std::env::var_os(REQUIRE_GPU).is_none(),
            "{REQUIRE_GPU} is set and there is no GPU adapter"
        );
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let blue = |device: &wgpu::Device, queue: &wgpu::Queue| {
        Texture::from_rgba8(
            device,
            queue,
            "blue",
            &[0, 0, 255, 255],
            1,
            1,
            Filter::Nearest,
        )
        .expect("one pixel for a 1x1 texture")
    };
    let mut backend = EguiBackend::new(&device, FORMAT);
    let first = blue(&device, &queue);
    let id = backend.register_view(&device, first.raw_view(), Filter::Nearest);

    backend.recreate(&device2, &queue2, FORMAT);
    let none = TexturesDelta::default();
    let unpointed = draw(&device2, &queue2, &mut backend, &covering(id), &none);
    assert_eq!(count(&unpointed, 2), 0, "its old view drew nothing");

    let second = blue(&device2, &queue2);
    backend.update_view(&device2, id, second.raw_view(), Filter::Nearest);
    let pointed = draw(&device2, &queue2, &mut backend, &covering(id), &none);
    assert_eq!(
        count(&pointed, 2),
        (SIZE * SIZE) as usize,
        "every pixel blue"
    );

    let next = backend.register_view(&device2, second.raw_view(), Filter::Nearest);
    assert_ne!(next, id, "a new id never reuses a reserved one");
}
