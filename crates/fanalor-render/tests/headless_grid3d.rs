//! The editor's overlays on a headless device: the ground grid's lines
//! fall where its spacing says and hide behind what stands on the ground,
//! the front plane's grid fills a view from the front where the ground's
//! is one line, and the cascade debug view tints a surface by the cascade
//! it reads.

mod common;

use common::shadows::{one_cascade, sun, top_down, white};
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec2, Vec3};
use fanalor_render::render3d::{
    Grid3D, GridPlane3D, Instance3D, Lighting3D, Look3D, Mesh3D, MeshDraw3D, Overlay3D, Scene3D,
    ShadowCasters3D, SurfaceMaterial3D, View3D, Winding,
};
use fanalor_render::{read_rgba8, Filter, Layer, RenderTarget};

const SIZE: u32 = 64;

/// Straight down over the origin, 4 m to each side, offset half a pixel so
/// whole metres fall on pixel centres: column (and row) `p` is at
/// `p / 8 − 4` metres, x (and z).
fn over_the_origin() -> View3D {
    top_down(-0.0625, -0.0625, 10.0, 4.0)
}

/// `instances` of `mesh` in `material` through `view`, with `overlay`:
/// `SIZE`² pixels read back.
fn shot(
    gpu: &mut Gpu,
    view: View3D,
    lighting: Lighting3D,
    body: Option<(&Mesh3D, &SurfaceMaterial3D, &[Instance3D])>,
    overlay: Overlay3D,
) -> Vec<[u8; 4]> {
    let (instances, draws): (&[Instance3D], Vec<MeshDraw3D<'_>>) = match body {
        Some((mesh, material, instances)) => (
            instances,
            vec![MeshDraw3D {
                mesh,
                material,
                instances: 0..instances.len() as u32,
                winding: Winding::CounterClockwise,
                skin: None,
            }],
        ),
        None => (&[], Vec::new()),
    };
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "overlay", format, SIZE, SIZE, Filter::Linear);
    let scene = Scene3D {
        view,
        instances,
        draws: &draws,
        particles: fanalor_render::render3d::ParticleDraws3D::NONE,
        decals: fanalor_render::render3d::Decals3D::NONE,
        clear: CLEAR,
        lighting,
        time: 0.0,
        casters: ShadowCasters3D::NONE,
        environment: None,
        overlay,
        skins: &[],
    };
    gpu.renderer
        .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
    read_rgba8(gpu.renderer.context(), target.texture(), SIZE, SIZE)
        .expect("the GPU hands the copy back")
        .as_chunks::<4>()
        .0
        .to_vec()
}

/// A white grid a metre apart, every line major, reaching far past the
/// picture.
fn metre_grid() -> Overlay3D {
    plane_grid(GridPlane3D::Ground)
}

/// [`metre_grid`] on `plane`.
fn plane_grid(plane: GridPlane3D) -> Overlay3D {
    Overlay3D {
        grid: Some(Grid3D {
            spacing: 1.0,
            major_every: 1,
            plane,
            center: Vec2::ZERO,
            extent: 100.0,
            color: [1.0; 4],
        }),
        cascade_tint: false,
    }
}

fn bright(p: [u8; 4]) -> bool {
    p[0].max(p[1]).max(p[2]) > 100
}

fn column(picture: &[[u8; 4]], x: u32) -> impl Iterator<Item = [u8; 4]> + '_ {
    (0..SIZE).map(move |y| picture[(y * SIZE + x) as usize])
}

#[test]
fn the_grid_s_lines_fall_where_its_spacing_says_and_hide_behind_a_cube() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let empty = shot(
        &mut gpu,
        over_the_origin(),
        Lighting3D::DARK,
        None,
        Overlay3D::NONE,
    );
    assert!(empty.iter().all(|&p| !bright(p)), "no grid, nothing drawn");

    let grid = shot(
        &mut gpu,
        over_the_origin(),
        Lighting3D::DARK,
        None,
        metre_grid(),
    );
    // Column 40 is x = 1 m, on a line all the way down; column 44 is
    // x = 1.5 m, between lines, crossed only by the eight z lines.
    let on = column(&grid, 40).filter(|&p| bright(p)).count();
    let between = column(&grid, 44).filter(|&p| bright(p)).count();
    assert!(on >= 60, "x = 1 m: {on} of {SIZE} rows bright");
    assert!(between <= 12, "x = 1.5 m: {between} of {SIZE} rows bright");
    // The axes: z = 0 (row 32) red, x = 0 (column 32) blue.
    let x_axis = grid[(32 * SIZE + 20) as usize];
    let z_axis = grid[(20 * SIZE + 32) as usize];
    assert!(x_axis[0] > x_axis[2] + 60, "the X axis is red: {x_axis:?}");
    assert!(z_axis[2] > z_axis[0] + 60, "the Z axis is blue: {z_axis:?}");

    // A green cube 1.5 m wide standing over x = 1, z = −2 (columns and
    // rows 34–46 and 10–22): the line under it is hidden.
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "cube", &cube()).expect("a cube");
    let material = unlit(&mut gpu.renderer);
    let block = [instance(
        Vec3::new(1.0, 0.75, -2.0),
        Quat::IDENTITY,
        1.5,
        GREEN,
    )];
    let hidden = shot(
        &mut gpu,
        over_the_origin(),
        Lighting3D::DARK,
        Some((&mesh, &material, &block)),
        metre_grid(),
    );
    for y in 12..=20 {
        let p = hidden[(y * SIZE + 40) as usize];
        assert!(is_green(p), "row {y} under the cube: {p:?}");
    }
    // Away from the cube, the line is still drawn.
    assert!(bright(hidden[(40 * SIZE + 40) as usize]));
}

/// From the front, 10 m out down −Z, orthographic, 4 m to each side and
/// offset half a pixel as [`over_the_origin`] is: column `p` is at
/// `p / 8 − 4` metres of x, row `p` at `4 − p / 8` of y.
fn from_the_front() -> View3D {
    View3D::orthographic(
        Affine3A::from_translation(Vec3::new(-0.0625, 0.0625, 10.0)),
        4.0,
        1.0,
        0.1,
        20.0,
    )
}

/// How many columns of `picture` have a bright pixel.
fn lit_columns(picture: &[[u8; 4]]) -> usize {
    (0..SIZE)
        .filter(|&x| column(picture, x).any(bright))
        .count()
}

#[test]
fn the_front_plane_s_grid_fills_a_view_from_the_front_where_the_ground_s_is_one_line() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let ground = shot(
        &mut gpu,
        from_the_front(),
        Lighting3D::DARK,
        None,
        metre_grid(),
    );
    // Edge-on, the ground is the one row y = 0 (row 32) at most.
    let rows = (0..SIZE)
        .filter(|&y| (0..SIZE).any(|x| bright(ground[(y * SIZE + x) as usize])))
        .count();
    assert!(rows <= 2, "the ground seen edge-on lights {rows} rows");

    let front = shot(
        &mut gpu,
        from_the_front(),
        Lighting3D::DARK,
        None,
        plane_grid(GridPlane3D::Front),
    );
    let lit = lit_columns(&front);
    assert_eq!(lit, SIZE as usize, "every column crosses a y line");
    // Its x lines: column 40 (x = 1 m) bright all the way down, column 44
    // (x = 1.5 m) only where the eight y lines cross it.
    let on = column(&front, 40).filter(|&p| bright(p)).count();
    let between = column(&front, 44).filter(|&p| bright(p)).count();
    assert!(on >= 60, "x = 1 m: {on} of {SIZE} rows bright");
    assert!(between <= 12, "x = 1.5 m: {between} of {SIZE} rows bright");
    // The axes in their colours: y = 0 (row 32) is X's red, x = 0
    // (column 32) Y's green.
    let x_axis = front[(32 * SIZE + 20) as usize];
    let y_axis = front[(20 * SIZE + 32) as usize];
    assert!(x_axis[0] > x_axis[1] + 60, "the X axis is red: {x_axis:?}");
    assert!(
        y_axis[1] > y_axis[0] + 60,
        "the Y axis is green: {y_axis:?}"
    );
}

#[test]
fn the_cascade_debug_view_tints_the_first_cascade_red() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let view = over_the_origin();
    let lighting = || sun(Vec3::new(0.3, -1.0, 0.2), &view, Some(one_cascade()), 256);
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(1.0)).expect("a square");
    let material = white(&mut gpu.renderer);
    let floor = [shadows::ground(Vec3::ZERO, 8.0)];
    let plain = shot(
        &mut gpu,
        view,
        lighting(),
        Some((&mesh, &material, &floor)),
        Overlay3D::NONE,
    );
    let tinted = shot(
        &mut gpu,
        view,
        lighting(),
        Some((&mesh, &material, &floor)),
        Overlay3D {
            grid: None,
            cascade_tint: true,
        },
    );
    let centre = (32 * SIZE + 36) as usize;
    let (p, t) = (plain[centre], tinted[centre]);
    assert!(p[0] > 60 && p[0].abs_diff(p[1]) < 8, "lit white: {p:?}");
    assert!(t[0].abs_diff(p[0]) < 8, "red kept: {p:?} → {t:?}");
    assert!(
        i32::from(t[1]) < i32::from(p[1]) - 40 && i32::from(t[2]) < i32::from(p[2]) - 40,
        "green and blue cut: {p:?} → {t:?}"
    );
    // With the tint off, nothing changes: the plain picture is the same
    // drawn twice.
    let again = shot(
        &mut gpu,
        view,
        lighting(),
        Some((&mesh, &material, &floor)),
        Overlay3D::NONE,
    );
    assert_eq!(plain, again);
}
