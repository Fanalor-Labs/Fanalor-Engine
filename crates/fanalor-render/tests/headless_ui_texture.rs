//! A UI drawn into a texture of its own (stage 179a) comes out in straight
//! alpha: half-transparent white over nothing is white at half alpha — not
//! the grey at a quarter the HUD's blending over a transparent clear
//! leaves — opaque red stays red, and nothing drawn stays transparent.
//! Two sizes in a row each draw at their own projection.
//!
//! A pixel nothing covers takes its covered neighbours' colour at alpha 0,
//! so filtering a magnified texture keeps an edge's colour instead of
//! darkening it; nothing drawn past the texture's edges — kept in the
//! scratch's corner, the wider first draw still about — reaches it.
//!
//! Skips itself when no GPU adapter is available.

use fanalor_render::pass::MeshDraw2D;
use fanalor_render::{
    read_rgba8, Filter, Layer, Mesh2D, Primitives, RenderTarget, Renderer, Vertex2D,
};

/// A quad from `(x0, y0)` to `(x1, y1)` in the target's pixels, y down.
fn quad(x0: f32, y0: f32, x1: f32, y1: f32, color: [f32; 4]) -> [Vertex2D; 4] {
    [
        Vertex2D::new([x0, y0], color, [0.0, 0.0]),
        Vertex2D::new([x0, y1], color, [0.0, 1.0]),
        Vertex2D::new([x1, y1], color, [1.0, 1.0]),
        Vertex2D::new([x1, y0], color, [1.0, 0.0]),
    ]
}

fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
}

#[test]
fn a_ui_texture_is_straight_alpha_at_its_own_size() {
    let Some(mut renderer) = Renderer::headless(64, 64) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let format = renderer.context().format();
    let white = renderer.white_bind_group().clone();
    for (width, height) in [(40, 20), (16, 32)] {
        let output = RenderTarget::new(&device, "panel", format, width, height, Filter::Linear);
        let (w, h) = (width as f32, height as f32);
        // Left half: white at half alpha; right half's top: opaque red;
        // past the right edge, overflowing it: green.
        let mut vertices = quad(0.0, 0.0, w / 2.0, h, [1.0, 1.0, 1.0, 0.5]).to_vec();
        vertices.extend(quad(w / 2.0, 0.0, w, h / 2.0, [1.0, 0.0, 0.0, 1.0]));
        vertices.extend(quad(w, 0.0, w + 30.0, h, [0.0, 1.0, 0.0, 1.0]));
        let mesh = Mesh2D::indexed(
            &device,
            &queue,
            "ui",
            &vertices,
            &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11],
        );
        let draws = [MeshDraw2D {
            texture: &white,
            normal: None,
            light_layers: fanalor_render::DEFAULT_LIGHT_LAYERS,
            primitives: Primitives::Triangles(0..18),
            material: None,
        }];
        renderer.render_ui_texture(
            &output,
            Layer {
                mesh: Some(&mesh),
                draws: &draws,
            },
        );
        let rgba =
            read_rgba8(renderer.context(), output.texture(), width, height).expect("read back");
        let half = pixel(&rgba, width, width / 4, height / 2);
        assert!(
            half[0] >= 254 && half[1] >= 254 && half[2] >= 254,
            "white kept white: {half:?} at {width} × {height}"
        );
        assert!((126..=129).contains(&half[3]), "half alpha: {half:?}");
        let red = pixel(&rgba, width, width * 3 / 4, height / 4);
        assert_eq!(red, [255, 0, 0, 255], "at {width} × {height}");
        let empty = pixel(&rgba, width, width * 3 / 4, height * 3 / 4);
        assert_eq!(
            empty,
            [0, 0, 0, 0],
            "nothing drawn, nothing near: {empty:?}"
        );
        let under_red = pixel(&rgba, width, width * 3 / 4, height / 2);
        assert_eq!(under_red, [255, 0, 0, 0], "the edge's colour, uncovered");
        let by_the_edge = pixel(&rgba, width, width - 1, height * 3 / 4);
        assert_eq!(
            by_the_edge,
            [0, 0, 0, 0],
            "no overflow at {width} × {height}"
        );
    }
}
