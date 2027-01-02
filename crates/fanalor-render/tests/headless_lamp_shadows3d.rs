//! A spot light's shadow tile, in pixels, from what the renderer is
//! handed: a caster that changes in its shader by the time, or by its
//! joints, has its shadow drawn again, and one that only might have is
//! drawn once. What a whole scene draws is `fanalor-core`'s
//! `lamp_shadows3d.rs` and `lamp_tiles3d.rs`.

mod common;

use common::custom::{layered, shading, shading_of, with_layers};
use common::shadows::{ground, top_down, white};
use common::surface::WHITE;
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{
    AlphaMode, CustomSlot, Instance3D, JointPalette3D, LampCasters3D, LampShadowSettings3D,
    LampShadows3D, LightList3D, Lighting3D, Look3D, Mesh3D, MeshData3D, MeshDraw3D, Overlay3D,
    ParticleDraws3D, PunctualLight, Scene3D, ShadowCasters3D, SkinVertex3D, SpotCone,
    StandardSurface, SurfaceLighting, SurfaceMaterial3D, SurfaceTextures, Winding,
};
use fanalor_render::texture::{DecodedImage, LayeredTexture, TextureLevels, TextureUse};
use fanalor_render::{read_rgba8, Filter, Layer, RenderTarget, Texture};

const SIDE: u32 = 64;

/// What casts: a mesh through a material, its joints' pose when it has any.
struct Caster<'a> {
    mesh: &'a Mesh3D,
    material: &'a SurfaceMaterial3D,
    at: Instance3D,
    pose: Option<JointPalette3D>,
}

/// A floor of 8 m seen from above at `time` seconds, lit by a spot light 4 m
/// over its middle that `caster`, out of the picture's sight, stands
/// before; and how many tiles it drew.
fn floor(gpu: &mut Gpu, time: f32, caster: &Caster<'_>) -> (Vec<[u8; 4]>, u64) {
    let plane = Mesh3D::new(&gpu.device, &gpu.queue, "floor", &square(4.0)).expect("a floor");
    let material = white(&mut gpu.renderer);
    let lamp = PunctualLight {
        position: Vec3::new(0.0, 4.0, 0.0),
        color: [1.0; 3],
        energy: 20.0,
        range: 10.0,
        spot: Some(SpotCone {
            direction: Vec3::NEG_Y,
            inner: 0.9,
            outer: 1.0,
        }),
    };
    let mut lamps = LampShadows3D::new(1024);
    assert!(lamps.cast(0, &lamp, &LampShadowSettings3D::default()));
    let lighting = Lighting3D {
        punctual: vec![lamp],
        lamp_shadows: Some(lamps),
        ..Lighting3D::DARK
    };
    let mut instances = [ground(Vec3::ZERO, 1.0)];
    instances[0].set_lights(&LightList3D::new(0, &[0]));
    let draws = [MeshDraw3D {
        mesh: &plane,
        material: &material,
        instances: 0..1,
        winding: Winding::CounterClockwise,
        skin: None,
    }];
    let skins: Vec<JointPalette3D> = caster.pose.iter().cloned().collect();
    let casters = [caster.at];
    let tiles: Vec<std::ops::Range<u32>> = std::iter::once(0..1).collect();
    let caster_draws = [MeshDraw3D {
        mesh: caster.mesh,
        material: caster.material,
        instances: 0..1,
        winding: Winding::CounterClockwise,
        skin: caster.pose.as_ref().map(|_| 0),
    }];
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "floor", format, SIDE, SIDE, Filter::Linear);
    let scene = Scene3D {
        view: top_down(0.0, 0.0, 3.9, 3.0),
        instances: &instances,
        draws: &draws,
        clear: CLEAR,
        lighting,
        time,
        casters: ShadowCasters3D {
            lamps: LampCasters3D {
                instances: &casters,
                draws: &caster_draws,
                tiles: &tiles,
            },
            ..ShadowCasters3D::NONE
        },
        environment: None,
        overlay: Overlay3D::NONE,
        skins: &skins,
        particles: ParticleDraws3D::NONE,
        decals: fanalor_render::render3d::Decals3D::NONE,
    };
    let before = gpu.renderer.lamp_tiles_drawn_3d();
    gpu.renderer
        .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
    let pixels = read_rgba8(gpu.renderer.context(), target.texture(), SIDE, SIDE)
        .expect("the GPU hands the copy back")
        .as_chunks::<4>()
        .0
        .to_vec();
    assert_eq!(gpu.renderer.context().uncaptured_errors(), 0);
    (pixels, gpu.renderer.lamp_tiles_drawn_3d() - before)
}

/// Whether the floor is dark `x` metres right of its middle and `z` down
/// the picture.
fn dark(pixels: &[[u8; 4]], x: f32, z: f32) -> bool {
    let pixel = |at: f32| ((at / 3.0 * 0.5 + 0.5) * SIDE as f32) as u32;
    pixels[(pixel(z) * SIDE + pixel(x)) as usize][0] < 20
}

/// A metre square facing up, 2 m over the floor: its shadow 2 m wide.
fn canopy() -> Instance3D {
    ground(Vec3::new(0.0, 2.0, 0.0), 1.0)
}

/// `source` over a surface cut out at half its alpha, or an opaque one.
fn through(gpu: &mut Gpu, source: &str, cut: bool) -> SurfaceMaterial3D {
    let surface = StandardSurface {
        alpha: if cut {
            AlphaMode::Mask(0.5)
        } else {
            AlphaMode::Opaque
        },
        double_sided: true,
        ..StandardSurface::DEFAULT
    };
    let custom = shading(source, &[], &[], SurfaceLighting::Lit);
    gpu.renderer
        .custom_surface_material(&surface, &SurfaceTextures::NONE, Some(&custom))
}

const PLAIN: &str = "fn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";

#[test]
fn a_cut_out_by_the_time_and_a_vertex_moved_by_it_cast_as_they_are_now() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let sheet = Mesh3D::new(&gpu.device, &gpu.queue, "sheet", &square(0.5)).expect("a sheet");
    let gone = "fn surface(in: SurfaceInput) -> Surface {
        var s = standard_surface(in);
        s.alpha = select(1.0, 0.0, in.time > 1.0);
        return s;
    }";
    let gone = through(&mut gpu, gone, true);
    assert!(gone.shadow_is_live());
    let shot = |gpu: &mut Gpu, material: &SurfaceMaterial3D, time: f32| {
        let caster = Caster {
            mesh: &sheet,
            material,
            at: canopy(),
            pose: None,
        };
        floor(gpu, time, &caster)
    };
    let (there, drawn) = shot(&mut gpu, &gone, 0.0);
    assert!(dark(&there, 0.0, 0.0) && !dark(&there, 1.5, 0.0) && drawn == 1);
    let (after, drawn) = shot(&mut gpu, &gone, 2.0);
    assert!(!dark(&after, 0.0, 0.0), "the shadow went with the cut-out");
    assert_eq!(drawn, 1);
    assert_eq!(shot(&mut gpu, &gone, 2.0).1, 1, "drawn every frame");

    let sways = format!(
        "{PLAIN}fn vertex_offset(in: VertexInput) -> vec3<f32> {{
            return vec3<f32>(in.time, 0.0, 0.0);
        }}"
    );
    let sways = through(&mut gpu, &sways, false);
    assert!(sways.shadow_is_live());
    assert!(dark(&shot(&mut gpu, &sways, 0.0).0, 0.0, 0.0));
    let (after, drawn) = shot(&mut gpu, &sways, 0.8);
    // 0.8 m at the light's half way is 1.6 on the floor.
    assert!(dark(&after, 1.6, 0.0) && !dark(&after, 0.0, 0.0) && drawn == 1);

    // What only colours by the time casts one shape, drawn once; and so
    // does a cut-out that does not read it.
    let glows = "fn surface(in: SurfaceInput) -> Surface {
        var s = standard_surface(in);
        s.emissive = vec3<f32>(in.time);
        return s;
    }";
    for (source, cut) in [(glows, false), (PLAIN, true)] {
        let material = through(&mut gpu, source, cut);
        assert!(!material.shadow_is_live());
        assert_eq!(shot(&mut gpu, &material, 0.0).1, 1, "another material");
        assert_eq!(shot(&mut gpu, &material, 5.0).1, 0);
    }
}

#[test]
fn a_colour_that_pulses_draws_no_tile_unless_it_may_shape_the_shadow() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let sheet = Mesh3D::new(&gpu.device, &gpu.queue, "sheet", &square(0.5)).expect("a sheet");
    let shifted = format!(
        "{PLAIN}fn vertex_offset(in: VertexInput) -> vec3<f32> {{
            return vec3<f32>(in.tint.r * 0.5, 0.0, 0.0);
        }}"
    );
    // A tile for a frame of a surface made again with another colour and
    // light of its own, as an animated material is, and tinted otherwise.
    let tiles = |gpu: &mut Gpu, alpha: AlphaMode, source: &str, double_sided: bool| {
        let custom = shading(source, &[], &[], SurfaceLighting::Lit);
        let mut drawn = Vec::new();
        for pulse in [0.2, 0.5, 0.8] {
            let surface = StandardSurface {
                base_color: [pulse, 0.5, 0.5, 1.0],
                emissive: [pulse * 4.0, 0.0, 0.0],
                alpha,
                double_sided,
                ..StandardSurface::DEFAULT
            };
            let material = gpu.renderer.custom_surface_material(
                &surface,
                &SurfaceTextures::NONE,
                Some(&custom),
            );
            let mut at = canopy();
            at.tint = [pulse, 1.0, 1.0, 1.0];
            let caster = Caster {
                mesh: &sheet,
                material: &material,
                at,
                pose: None,
            };
            let (pixels, tiles) = floor(gpu, 0.0, &caster);
            assert!(dark(&pixels, 0.5, 0.0), "it casts");
            drawn.push(tiles);
        }
        drawn
    };
    let opaque = AlphaMode::Opaque;
    assert_eq!(tiles(&mut gpu, opaque, PLAIN, true), [1, 0, 0]);
    // Another shader of the same shape, too; its sides are another shape.
    let other = format!("// Another.\n{PLAIN}");
    assert_eq!(tiles(&mut gpu, opaque, &other, true), [0, 0, 0]);
    assert_eq!(tiles(&mut gpu, opaque, PLAIN, false), [1, 0, 0]);
    // What its colour may cut or move is drawn as it is now.
    assert_eq!(
        tiles(&mut gpu, AlphaMode::Mask(0.5), PLAIN, true),
        [1, 1, 1]
    );
    assert_eq!(tiles(&mut gpu, opaque, &shifted, true), [1, 1, 1]);
}

#[test]
fn a_cut_out_by_a_picture_a_camera_draws_into_is_live() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let format = gpu.renderer.context().format();
    let screen = RenderTarget::new(&gpu.device, "screen", format, 8, 8, Filter::Linear);
    let screen = Texture::of_target(&gpu.device, &screen, Filter::Linear);
    let still = Texture::white(&gpu.device, &gpu.queue);
    let cut = StandardSurface {
        alpha: AlphaMode::Mask(0.5),
        ..StandardSurface::DEFAULT
    };
    for (texture, surface, live) in [
        (&screen, cut, true),
        (&still, cut, false),
        (&screen, StandardSurface::DEFAULT, false),
    ] {
        let textures = SurfaceTextures {
            base_color: Some(texture),
            ..SurfaceTextures::NONE
        };
        let material = gpu.renderer.surface_material(&surface, &textures);
        assert_eq!(material.shadow_is_live(), live);
    }
    // A frame cut from it is drawn into as it is.
    let frame = screen.one_level();
    assert!(frame.is_drawn_into() && !still.one_level().is_drawn_into());
}

#[test]
fn a_cut_out_casts_by_its_cutoff_and_by_the_levels_it_reads_now() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let sheet = Mesh3D::new(&gpu.device, &gpu.queue, "sheet", &square(0.5)).expect("a sheet");
    // Alpha alternating 255 and 51 a texel, so what passes a cutoff far
    // away is what the levels were made to keep.
    let side = 256;
    let image = DecodedImage {
        rgba: (0..side * side)
            .flat_map(|i| {
                [
                    255,
                    255,
                    255,
                    if (i % side + i / side) % 2 == 0 {
                        255
                    } else {
                        51
                    },
                ]
            })
            .collect(),
        width: side,
        height: side,
    };
    let of = |cutoff: f32| TextureUse::cut_out(cutoff);
    let first = TextureLevels::of(&image, of(0.5));
    let mut texture = Texture::from_levels(
        &gpu.device,
        &gpu.queue,
        "leaf",
        &image,
        &[first],
        Filter::Linear,
    )
    .expect("a texture");
    // The material a frame draws: the last while it is current, as the
    // engine keeps it.
    let mut kept: Option<SurfaceMaterial3D> = None;
    let mut shot = |gpu: &mut Gpu, texture: &Texture, cutoff: f32| {
        let surface = StandardSurface {
            alpha: AlphaMode::Mask(cutoff),
            double_sided: true,
            ..StandardSurface::DEFAULT
        };
        let textures = SurfaceTextures {
            base_color: Some(texture),
            ..SurfaceTextures::NONE
        };
        let layouts = gpu.renderer.surface_layouts().clone();
        let material = kept
            .take()
            .filter(|m| m.is_current(&layouts, &surface, &textures, None))
            .unwrap_or_else(|| gpu.renderer.surface_material(&surface, &textures));
        let caster = Caster {
            mesh: &sheet,
            material: &material,
            at: canopy(),
            pose: None,
        };
        let out = floor(gpu, 0.0, &caster);
        kept = Some(material);
        out
    };
    assert_eq!(shot(&mut gpu, &texture, 0.5).1, 1);
    assert_eq!(shot(&mut gpu, &texture, 0.5).1, 0, "nothing changed");
    // A cutoff that moves, its levels the nearest there are.
    assert_eq!(shot(&mut gpu, &texture, 0.9).1, 1, "another cutoff");
    let (stand_in, drawn) = shot(&mut gpu, &texture, 0.9);
    assert_eq!(drawn, 0);
    // Its own levels arrive.
    let late = TextureLevels::of(&image, of(0.9));
    texture
        .add_levels(&gpu.device, &gpu.queue, "leaf", &image, &late)
        .expect("its own levels");
    let (own, drawn) = shot(&mut gpu, &texture, 0.9);
    assert_eq!(drawn, 1, "the levels it reads changed");
    assert!(own != stand_in, "and with them its shadow");
    assert_eq!(shot(&mut gpu, &texture, 0.9).1, 0);
    // And go, and it reads the others again.
    texture.drop_levels(of(0.9));
    assert!(shot(&mut gpu, &texture, 0.9).0 == stand_in);
}

#[test]
fn a_cut_out_casts_by_the_layers_it_has_now() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let sheet = Mesh3D::new(&gpu.device, &gpu.queue, "sheet", &square(0.5)).expect("a sheet");
    let custom = shading_of(
        "fn surface(in: SurfaceInput) -> Surface {
            var s = standard_surface(in);
            s.alpha = textureSample(leaves, surface_sampler, in.uv, 1).r;
            return s;
        }",
        &[],
        &[CustomSlot::layers("leaves", 2)],
        SurfaceLighting::Lit,
    );
    let surface = StandardSurface {
        alpha: AlphaMode::Mask(0.5),
        double_sided: true,
        ..StandardSurface::DEFAULT
    };
    let layers = |gpu: &Gpu, greys: [u8; 2]| {
        let pixels = greys.map(|grey| vec![grey, grey, grey, 255]);
        layered(gpu, TextureUse::Data, (1, 1), &pixels)
    };
    // The material a frame draws: the last while it is current.
    let mut kept: Option<SurfaceMaterial3D> = None;
    let mut shot = |gpu: &mut Gpu, leaves: Option<&LayeredTexture>| {
        let textures = with_layers(leaves.as_slice());
        let layouts = gpu.renderer.surface_layouts().clone();
        let material = kept
            .take()
            .filter(|m| m.is_current(&layouts, &surface, &textures, Some(&custom)))
            .unwrap_or_else(|| {
                let (device, queue) = (&gpu.device, &gpu.queue);
                let custom = Some(&custom);
                SurfaceMaterial3D::new(device, queue, &layouts, &surface, &textures, custom)
            });
        assert!(!material.shadow_is_live(), "drawn once, not every frame");
        let caster = Caster {
            mesh: &sheet,
            material: &material,
            at: canopy(),
            pose: None,
        };
        let out = floor(gpu, 0.0, &caster);
        kept = Some(material);
        out
    };
    // White until its layers are made, and so whole.
    let (whole, drawn) = shot(&mut gpu, None);
    assert_eq!(drawn, 1);
    let mut leaves = layers(&gpu, [255, 0]);
    let (gone, drawn) = shot(&mut gpu, Some(&leaves));
    assert_eq!(drawn, 1, "its layers arrived");
    assert!(!nearly(&gone, &whole), "and cut it all out");
    assert_eq!(shot(&mut gpu, Some(&leaves)).1, 0, "nothing changed");
    // One written again in the texture there is.
    let white = DecodedImage {
        rgba: vec![255; 4],
        width: 1,
        height: 1,
    };
    leaves.write(&gpu.queue, 1, &white, &[]).expect("a texel");
    let (again, drawn) = shot(&mut gpu, Some(&leaves));
    assert_eq!(drawn, 1, "a layer written again");
    assert!(nearly(&again, &whole), "white once more");
    // And another texture in its place.
    let others = layers(&gpu, [255, 0]);
    let (again, drawn) = shot(&mut gpu, Some(&others));
    assert_eq!(drawn, 1, "others in their place");
    assert!(nearly(&again, &gone), "and cut out again");
}

/// Whether `a` and `b` are one picture, but for the level a tile drawn again
/// into another cell may round to.
fn nearly(a: &[[u8; 4]], b: &[[u8; 4]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(a, b)| a.abs_diff(*b) <= 1)
}

#[test]
fn a_posed_skin_casts_its_pose_and_a_still_one_is_drawn_once() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // A metre square all held by one joint.
    let mut data: MeshData3D = square(0.5);
    data.skin = vec![SkinVertex3D::new([0; 4], [1.0, 0.0, 0.0, 0.0]); data.vertices.len()];
    let sheet = Mesh3D::new(&gpu.device, &gpu.queue, "sheet", &data).expect("a skinned sheet");
    let material = through(&mut gpu, PLAIN, false);
    let flat = Affine3A::from_rotation_translation(
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        Vec3::new(0.0, 2.0, 0.0),
    );
    let shot = |gpu: &mut Gpu, along: f32| {
        let pose = Affine3A::from_translation(Vec3::new(along, 0.0, 0.0));
        let caster = Caster {
            mesh: &sheet,
            material: &material,
            at: Instance3D::new(flat, WHITE).expect("a placement"),
            pose: Some(JointPalette3D::new(&[pose]).expect("one joint")),
        };
        floor(gpu, 0.0, &caster)
    };
    let (rest, drawn) = shot(&mut gpu, 0.0);
    assert!(dark(&rest, 0.0, 0.0) && !dark(&rest, 1.6, 0.0) && drawn == 1);
    assert_eq!(shot(&mut gpu, 0.0).1, 0, "the same pose");
    let (posed, drawn) = shot(&mut gpu, 0.8);
    assert!(dark(&posed, 1.6, 0.0) && !dark(&posed, 0.0, 0.0) && drawn == 1);
    // Back in a pose the map still holds.
    let (back, drawn) = shot(&mut gpu, 0.0);
    assert!(back == rest && drawn == 0);
}
