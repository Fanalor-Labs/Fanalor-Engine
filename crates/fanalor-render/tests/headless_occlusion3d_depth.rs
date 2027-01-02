//! What ambient occlusion is made from, on a headless device: the opaque
//! surfaces as the main pass draws them — cut out, moved by their material,
//! posed by their joints — and not the blended, nor a sprite.

mod common;

use common::custom::shading;
use common::occlusion::*;
use common::surface::WHITE;
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::material::Uniform;
use fanalor_render::render3d::{
    AlphaMode, AmbientOcclusion3D, Decals3D, Instance3D, JointPalette3D, Mesh3D, MeshDraw3D,
    ParticleDraws3D, SkinVertex3D, StandardSurface, SurfaceLighting, SurfaceMaterial3D,
    SurfaceTextures,
};

const SIZE: u32 = 192;

/// What stands before the corner: a mesh, its material, where, and how it is
/// posed.
struct Thing<'a> {
    mesh: &'a Mesh3D,
    material: &'a SurfaceMaterial3D,
    at: Instance3D,
    pose: Option<&'a JointPalette3D>,
}

/// The corner with `things` in it, with ambient occlusion and without.
fn pictures(gpu: &mut Gpu, things: &[Thing<'_>]) -> [Vec<[u8; 4]>; 2] {
    let quad = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(1.0)).expect("a mesh");
    let white = shadows::white(&mut gpu.renderer);
    let mut instances = corner().to_vec();
    let mut skins = Vec::new();
    let mut draws = vec![of(&quad, &white, 0..2)];
    for thing in things {
        let at = instances.len() as u32;
        instances.push(thing.at);
        skins.extend(thing.pose.cloned());
        draws.push(MeshDraw3D {
            skin: thing.pose.map(|_| skins.len() as u32 - 1),
            ..of(thing.mesh, thing.material, at..at + 1)
        });
    }
    let shot = Shot {
        size: (SIZE, SIZE),
        view: at_the_wall(1.0),
        lighting: ambient(),
        instances: &instances,
        draws: &draws,
        particles: ParticleDraws3D::NONE,
        skins: &skins,
        decals: Decals3D::NONE,
    };
    let look = Some(AmbientOcclusion3D::default());
    [gpu.occluded(&shot, look), gpu.occluded(&shot, None)]
}

/// [`pictures`]' first.
fn picture(gpu: &mut Gpu, things: &[Thing<'_>]) -> Vec<[u8; 4]> {
    let [on, _] = pictures(gpu, things);
    on
}

/// A metre's cube against the wall and the floor, which both darken by.
fn against_the_wall() -> Vec3 {
    Vec3::new(0.3, 0.5, 0.52)
}

fn placed(at: Vec3) -> Instance3D {
    instance(at, Quat::IDENTITY, 1.0, WHITE)
}

/// Pixels apart by more than a rounding.
fn unlike(a: &[[u8; 4]], b: &[[u8; 4]]) -> usize {
    a.iter()
        .zip(b)
        .filter(|(a, b)| a[1].abs_diff(b[1]) > 1)
        .count()
}

/// A standard surface cut out where its texture's alpha is under a half.
fn cut(gpu: &mut Gpu, alphas: &[u8]) -> SurfaceMaterial3D {
    let texels: Vec<[u8; 4]> = alphas.iter().map(|a| [255, 255, 255, *a]).collect();
    let texture = surface::strip(gpu, &texels);
    gpu.renderer.surface_material(
        &StandardSurface {
            alpha: AlphaMode::Mask(0.5),
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures {
            base_color: Some(&texture),
            ..SurfaceTextures::NONE
        },
    )
}

#[test]
fn what_is_cut_out_of_a_surface_darkens_nothing() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    for samples in [1, 4] {
        gpu.renderer.set_msaa(samples);
        let quad = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(0.5)).expect("a mesh");
        let (gone, whole) = (cut(&mut gpu, &[0]), cut(&mut gpu, &[255]));
        let white = shadows::white(&mut gpu.renderer);
        let at = placed(Vec3::new(0.0, 1.5, 0.15));
        let mut with = |material| {
            let thing = Thing {
                mesh: &quad,
                material,
                at,
                pose: None,
            };
            picture(&mut gpu, &[thing])
        };
        let (gone, whole, opaque) = (with(&gone), with(&whole), with(&white));
        let empty = picture(&mut gpu, &[]);
        // Another pipeline than what it is held to: a level of rounding.
        assert!(apart(&gone, &empty) <= 1, "all of it cut out");
        assert!(apart(&whole, &opaque) <= 1, "none of it cut out");
        let round = unlike(&whole, &empty);
        assert!(round > 200, "the wall behind darkens round it: {round}");
    }
}

/// A half of a square cut out leaves what half a square does.
#[test]
fn a_cut_out_darkens_by_the_shape_it_shows() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let quad = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(0.5)).expect("a mesh");
    let half = cut(&mut gpu, &[0, 0, 0, 0, 255, 255, 255, 255]);
    let white = shadows::white(&mut gpu.renderer);
    let cut_out = Thing {
        mesh: &quad,
        material: &half,
        at: placed(Vec3::new(0.0, 1.5, 0.15)),
        pose: None,
    };
    let narrow = Thing {
        mesh: &quad,
        material: &white,
        at: scaled(
            Vec3::new(0.25, 1.5, 0.15),
            Quat::IDENTITY,
            Vec3::new(0.5, 1.0, 1.0),
            WHITE,
        ),
        pose: None,
    };
    let (cut_out, narrow) = (picture(&mut gpu, &[cut_out]), picture(&mut gpu, &[narrow]));
    // The texture is filtered over its cut, the mesh's edge is not.
    let unlike = unlike(&cut_out, &narrow);
    assert!(unlike < 60, "{unlike} pixels");
}

#[test]
fn a_surface_its_material_moves_or_shapes_darkens_where_it_is_drawn() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = Mesh3D::new(&gpu.device, &gpu.queue, "cube", &cube()).expect("a mesh");
    // Moved back to the wall by its vertices, and cut out over 0.6 metres by
    // what its own `surface()` says.
    let source = "fn surface(in: SurfaceInput) -> Surface {
    var s = standard_surface(in);
    s.alpha = select(0.0, 1.0, in.world.y < material.top);
    return s;
}
fn vertex_offset(in: VertexInput) -> vec3<f32> {
    return vec3<f32>(0.0, 0.0, -material.back);
}
";
    let uniforms = [("back", Uniform::Float(1.0)), ("top", Uniform::Float(0.6))];
    let custom = shading(source, &uniforms, &[], SurfaceLighting::Lit);
    let surface = StandardSurface {
        alpha: AlphaMode::Mask(0.5),
        double_sided: true,
        ..StandardSurface::DEFAULT
    };
    let moved =
        gpu.renderer
            .custom_surface_material(&surface, &SurfaceTextures::NONE, Some(&custom));
    let white = shadows::white(&mut gpu.renderer);
    let at = against_the_wall();
    let by_its_material = Thing {
        mesh: &mesh,
        material: &moved,
        at: placed(at + Vec3::Z),
        pose: None,
    };
    let box_of = |height: f32| Thing {
        mesh: &mesh,
        material: &white,
        at: scaled(
            at.with_y(height * 0.5),
            Quat::IDENTITY,
            Vec3::new(1.0, height, 1.0),
            WHITE,
        ),
        pose: None,
    };
    let moved = picture(&mut gpu, &[by_its_material]);
    let as_high = picture(&mut gpu, &[box_of(0.6)]);
    let whole = picture(&mut gpu, &[box_of(1.0)]);
    let empty = picture(&mut gpu, &[]);
    // What is round it, right of where it shows and the wall over a metre:
    // darkened by what is drawn, not by where the mesh is nor by all of it.
    let round = |picture: &[[u8; 4]]| -> Vec<[u8; 4]> {
        let rows = picture.chunks(SIZE as usize).enumerate();
        rows.flat_map(|(y, row)| row[if y < 113 { 0 } else { 142 }..].to_vec())
            .collect()
    };
    let to = |other: &[[u8; 4]]| unlike(&round(&moved), &round(other));
    let (as_high, whole, empty) = (to(&as_high), to(&whole), to(&empty));
    println!("unlike: {as_high}, {whole}, {empty}");
    // Its vertices come to the box's by other sums, and a rasterizer may give
    // a pixel of an edge to one and not the other.
    assert!(as_high <= 8, "{as_high}");
    assert!(whole > 100 && empty > 100, "{whole}, {empty}");
}

#[test]
fn a_skinned_mesh_darkens_where_its_joints_put_it() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let rigid = Mesh3D::new(&gpu.device, &gpu.queue, "cube", &cube()).expect("a mesh");
    let mut data = cube();
    data.skin = vec![SkinVertex3D::new([0; 4], [1.0, 0.0, 0.0, 0.0]); data.vertices.len()];
    let skinned = Mesh3D::new(&gpu.device, &gpu.queue, "skinned", &data).expect("a mesh");
    let white = shadows::white(&mut gpu.renderer);
    let moved = Affine3A::from_translation(Vec3::new(-0.9, 0.0, -1.0));
    let pose = JointPalette3D::new(&[moved]).expect("a joint");
    let at = against_the_wall() + Vec3::new(0.9, 0.0, 1.0);
    let posed = Thing {
        mesh: &skinned,
        material: &white,
        at: placed(at),
        pose: Some(&pose),
    };
    let there = Thing {
        mesh: &rigid,
        material: &white,
        at: placed(against_the_wall()),
        pose: None,
    };
    let (posed, there) = (picture(&mut gpu, &[posed]), picture(&mut gpu, &[there]));
    assert!(apart(&posed, &there) <= 1, "{}", apart(&posed, &there));
    assert!(unlike(&there, &picture(&mut gpu, &[])) > 500);
}

#[test]
fn the_blended_and_a_sprite_neither_darken_nor_are_darkened() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let quad = Mesh3D::new(&gpu.device, &gpu.queue, "square", &square(0.5)).expect("a mesh");
    let mut material = |surface| {
        gpu.renderer
            .surface_material(&surface, &SurfaceTextures::NONE)
    };
    let blended = material(StandardSurface {
        alpha: AlphaMode::Blend,
        ..StandardSurface::DEFAULT
    });
    let sprite = material(StandardSurface {
        alpha: AlphaMode::Mask(0.5),
        ambient_occlusion: false,
        ..StandardSurface::DEFAULT
    });
    // Over the seam, its darkest: what is drawn there is as light as ever,
    // and round it is what there is without.
    let empty = pictures(&mut gpu, &[]);
    for (what, material) in [("blended", &blended), ("a sprite", &sprite)] {
        let thing = Thing {
            mesh: &quad,
            material,
            at: placed(Vec3::new(0.0, 0.3, 0.1)),
            pose: None,
        };
        let [on, off] = pictures(&mut gpu, &[thing]);
        let middle = (158 * SIZE + SIZE / 2) as usize;
        assert!(unlike(&empty[0][middle..=middle], &empty[1][middle..=middle]) > 0);
        assert_eq!(on[middle], off[middle], "{what}");
        // Each pixel is the thing's, lit in full, or the corner's.
        let own = on.iter().zip(&empty[0]).zip(&off);
        let strange = own.filter(|((on, empty), off)| on != empty && on != off);
        assert_eq!(strange.count(), 0, "{what}");
    }
}
