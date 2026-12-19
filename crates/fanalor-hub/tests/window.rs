//! The Hub's window, drawn headless through the engine's egui backend: two
//! projects listed, one of them gone from disk.
//!
//! Without a GPU adapter the test skips, unless `FANALOR_REQUIRE_GPU` is
//! set (CI sets it, on lavapipe). A failure keeps the picture in the
//! testkit's artifacts folder.

use std::path::Path;
use std::sync::Arc;

use fanalor_core::egui::{self, epaint, pos2, Pos2, Rect, Shape};
use fanalor_hub::generator::EngineTemplate;
use fanalor_hub::hub::Hub;
use fanalor_hub::paths::HubPaths;
use fanalor_hub::projects::{Project, ProjectList};
use fanalor_hub::toolchain::Toolchain;
use fanalor_hub::ui::{HubWindow, PROBLEM};
use fanalor_render::egui_backend::{EguiBackend, ScreenDescriptor};
use fanalor_render::target::RenderTarget;
use fanalor_render::{wgpu, Filter};
use fanalor_testkit::{
    artifacts_root, headless_device, read_texture, scratch_root, Evidence, Rgba,
};

/// Set to `1`, a machine with no GPU adapter fails instead of skipping.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";
const WIDTH: u32 = 1100;
const HEIGHT: u32 = 680;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Frames laid out before the one read: a grid sizes its columns from the
/// frame before.
const FRAMES: usize = 3;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("in a folder")).expect("folder");
    std::fs::write(path, text).expect("write");
}

/// A standalone project's three files, on engine `v0.6.0` by git.
fn project(folder: &Path) {
    let engine = r#"{ git = "https://example.invalid/fanalor", tag = "v0.6.0" }"#;
    write(
        &folder.join("Cargo.toml"),
        &format!(
            "[workspace]\nmembers = [\"game\", \"editor\"]\n\n[workspace.dependencies]\nfanalor-core = {engine}\nfanalor-editor = {engine}\n"
        ),
    );
    write(
        &folder.join("game/build.ron"),
        "(version: 1, name: \"Courtyard\", game: (package: \"courtyard\"))",
    );
    write(
        &folder.join("editor/Cargo.toml"),
        "[package]\nname = \"courtyard-editor\"\nversion = \"0.1.0\"\n",
    );
}

/// A Hub whose list holds `Courtyard` (on disk) and `Old Prototype` (not).
fn hub(root: &Path) -> Hub {
    let paths = HubPaths::at(root.join("hub"));
    let here = root.join("Courtyard");
    project(&here);
    let mut list = ProjectList::empty(paths.projects_file());
    list.add(Project::new("Courtyard", &here)).expect("added");
    list.add(Project::new("Old Prototype", root.join("Old Prototype")))
        .expect("added");
    list.save().expect("saved");
    let toolchain = Ok(Toolchain {
        cargo: "cargo".into(),
        rustup: None,
    });
    Hub::with(paths, toolchain, Arc::new(EngineTemplate))
}

/// Every text drawn, with the rectangle it covers.
fn texts(shapes: &[epaint::ClippedShape]) -> Vec<(String, Rect)> {
    fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            Shape::Text(text) => out.push((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn count(texts: &[(String, Rect)], wanted: &str) -> usize {
    texts.iter().filter(|(text, _)| text == wanted).count()
}

/// Close to [`PROBLEM`]: a glyph's core, not its blended edge.
fn is_problem(pixel: Rgba) -> bool {
    let near = |got: u8, want: u8| (i32::from(got) - i32::from(want)).abs() <= 30;
    near(pixel.r, PROBLEM.r()) && near(pixel.g, PROBLEM.g()) && near(pixel.b, PROBLEM.b())
}

fn problem_pixels(pixels: &[Rgba], rect: Rect) -> usize {
    let (x0, y0) = (
        rect.min.x.floor().max(0.0) as u32,
        rect.min.y.floor().max(0.0) as u32,
    );
    let (x1, y1) = (
        (rect.max.x.ceil() as u32).min(WIDTH),
        (rect.max.y.ceil() as u32).min(HEIGHT),
    );
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| pixels[(y * WIDTH + x) as usize]))
        .filter(|p| is_problem(*p))
        .count()
}

fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    window: &mut HubWindow,
) -> (Vec<(String, Rect)>, Vec<Rgba>) {
    let ctx = egui::Context::default();
    let mut backend = EguiBackend::new(device, FORMAT);
    let target = RenderTarget::new(device, "hub-window", FORMAT, WIDTH, HEIGHT, Filter::Nearest);
    let screen = ScreenDescriptor {
        width: WIDTH,
        height: HEIGHT,
        pixels_per_point: 1.0,
    };
    let mut seen = Vec::new();
    for frame in 0..FRAMES {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_max(
                Pos2::ZERO,
                pos2(WIDTH as f32, HEIGHT as f32),
            )),
            time: Some(frame as f64 / 60.0),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| window.show(ui));
        seen = texts(&output.shapes);
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        backend.prepare(device, queue, &primitives, &output.textures_delta, screen);
    }

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("hub-window"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hub-window"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.view(),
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
        backend.render(&mut pass);
    }
    queue.submit(Some(encoder.finish()));
    (
        seen,
        read_texture(device, queue, target.texture(), WIDTH, HEIGHT),
    )
}

#[test]
fn the_hub_lists_2_projects_and_draws_the_1_missing_in_red() {
    let Some((device, queue)) = headless_device() else {
        assert!(
            std::env::var_os(REQUIRE_GPU).is_none(),
            "{REQUIRE_GPU} is set and there is no GPU adapter"
        );
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let root = scratch_root();
    let mut window = HubWindow::new(hub(&root));
    assert_eq!(window.hub.rows().len(), 2);
    assert_eq!(
        window.hub.rows().iter().filter(|r| r.is_missing()).count(),
        1
    );

    let (texts, pixels) = draw(&device, &queue, &mut window);

    let mut evidence = Evidence::new();
    let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
    evidence.keep("hub-two-projects", WIDTH, HEIGHT, &bytes);
    let missing: Vec<Rect> = texts
        .iter()
        .filter(|(text, _)| text == "missing")
        .map(|(_, rect)| *rect)
        .collect();
    let red = missing
        .first()
        .map_or(0, |rect| problem_pixels(&pixels, *rect));
    let checks = [
        ("Courtyard listed", count(&texts, "Courtyard") == 1),
        ("Old Prototype listed", count(&texts, "Old Prototype") == 1),
        ("1 missing", missing.len() == 1),
        ("the missing one drawn red", red >= 5),
        ("2 Remove from list", count(&texts, "Remove from list") == 2),
        (
            "1 Open: the missing one has none",
            count(&texts, "Open") == 1,
        ),
        ("its engine's tag", count(&texts, "v0.6.0") == 1),
    ];
    let failed: Vec<&str> = checks
        .iter()
        .filter(|(_, ok)| !ok)
        .map(|(name, _)| *name)
        .collect();
    if !failed.is_empty() {
        let report = evidence.write(
            &artifacts_root().join("hub-window"),
            &[format!("{red} red pixels; texts: {texts:?}")],
        );
        panic!("{failed:?} failed\n{}", report.text);
    }
}
