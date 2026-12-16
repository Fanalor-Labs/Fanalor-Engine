//! Targets the engine draws into with no file behind them (stage 179a, a
//! UI panel's): made at a size under a handle, made again at another size
//! under the same handle, and made again at their size on a second device,
//! as after a lost one — then cleared there, which fails on a target left
//! on the first device. New pixels under an old handle move its revision,
//! and no other's.

use fanalor_assets::Textures;
use fanalor_jobs::JobPool;
use fanalor_render::wgpu;
use fanalor_testkit::{headless_device, scratch_root};

/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

fn clear(device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView) {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("made-target-clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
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
    queue.submit(Some(encoder.finish()));
}

#[test]
fn a_made_target_keeps_its_handle_through_a_resize_and_a_new_device() {
    let Some((device, queue)) = headless_device() else {
        assert!(
            std::env::var(REQUIRE_GPU).is_err(),
            "{REQUIRE_GPU} is set and there is no GPU adapter"
        );
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let root = scratch_root().keep();
    let layout = fanalor_render::texture::bind_group_layout(&device);
    let mut textures = Textures::new(&device, &queue, &layout, &root);
    let panel = textures.insert_target(&device, "panel", 400, 200);
    let made = textures.made_target(panel).expect("made");
    assert_eq!((made.width(), made.height()), (400, 200));
    assert_eq!(textures.try_get(panel).map(|t| t.width()), Some(400));
    assert_eq!(textures.loaded().count(), 0, "no file behind it");

    assert!(
        !textures.resize_target(&device, panel, 400, 200),
        "same size"
    );
    let other = textures.insert_target(&device, "other", 4, 4);
    assert_eq!(textures.revision_of(panel), 0);
    assert!(textures.resize_target(&device, panel, 128, 64));
    assert_eq!(textures.revision_of(panel), 1, "new pixels, old handle");
    assert_eq!(textures.revision_of(other), 0, "another handle's");
    let made = textures.made_target(panel).expect("still made");
    assert_eq!((made.width(), made.height()), (128, 64));
    assert_eq!(textures.try_get(panel).map(|t| t.height()), Some(64));
    let placeholder = textures.placeholder();
    assert!(
        !textures.resize_target(&device, placeholder, 8, 8),
        "not one"
    );

    let Some((device2, queue2)) = headless_device() else {
        panic!("a second device where the first opened");
    };
    let layout2 = fanalor_render::texture::bind_group_layout(&device2);
    let jobs = JobPool::new(1);
    textures.recreate(&device2, &queue2, &layout2, &jobs);
    let made = textures.made_target(panel).expect("made again");
    assert_eq!((made.width(), made.height()), (128, 64));
    assert!(!textures.is_broken(panel));
    assert_eq!(textures.revision_of(panel), 2, "made again");
    clear(&device2, &queue2, made.view());
    fanalor_testkit::wait_idle(&device2);
}
