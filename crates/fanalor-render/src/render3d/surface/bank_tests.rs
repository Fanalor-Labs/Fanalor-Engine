//! The bank on a real device: a shader the GPU refuses is caught in its
//! validation scope, marked broken and drawn as the standard.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;
use crate::material::Layout;
use crate::render3d::{
    Instance3D, Lighting3D, Look3D, Mesh3D, MeshData3D, MeshDraw3D, Overlay3D, Scene3D,
    ShadowCasters3D, Vertex3D, View3D, Winding,
};

fn key(shader: &SurfaceShader) -> SurfaceKey {
    SurfaceKey {
        shader: shader.revision(),
        vertex: SurfaceVertex::Plain,
        alpha: AlphaClass::Opaque,
        double_sided: false,
        winding: Winding::CounterClockwise,
        pass: SurfacePass::Main,
    }
}

#[test]
fn a_shader_the_gpu_refuses_is_marked_broken_and_drawn_as_the_standard() {
    let Some(gpu) = crate::GpuContext::headless(16, 16) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let (device, queue) = (gpu.device(), gpu.queue());
    let layouts = SurfaceLayouts::new(device, queue);
    let mut bank = SurfaceBank::new(device, &layouts, wgpu::TextureFormat::Rgba16Float, 1);
    // Valid WGSL binding what the pipeline's layout does not have: what
    // `SurfaceShader::new` refuses, made here unchecked, as a stand-in for
    // what only a browser's compiler refuses.
    let layout = Layout::new(&BTreeMap::new()).expect("nothing fits");
    let source = "@group(2) @binding(1) var extra: texture_2d<f32>;\nfn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.base_color = textureSample(extra, surface_sampler, in.uv).rgb;\n    return s;\n}\n";
    let composed = compose_surface(source, &layout, &[], SurfaceLighting::Lit).expect("composes");
    let refused = Arc::new(SurfaceShader::unchecked(composed));
    let standard = SurfaceShader::standard();
    bank.begin();
    bank.prepare(device, key(&refused), &refused);
    assert!(bank.is_broken(refused.revision()), "caught in its scope");
    assert!(!bank.is_broken(standard.revision()));
    let drawn = bank.pipeline(key(&refused)).expect("a pipeline still");
    assert!(
        Some(drawn) == bank.pipeline(key(&standard)),
        "its draws use the standard's"
    );
    assert_eq!(
        gpu.uncaptured_errors(),
        0,
        "the scope took it, not the handler"
    );
    // Asked again, it is not made again.
    let made = bank.len();
    bank.begin();
    bank.prepare(device, key(&refused), &refused);
    assert_eq!(bank.len(), made);
    // Let go by its materials, its mark goes with it.
    let revision = refused.revision();
    drop(refused);
    bank.begin();
    assert!(!bank.is_broken(revision));
}

#[test]
fn a_refused_shader_with_layers_draws_the_standard_with_its_own_group() {
    let Some(mut renderer) = crate::Renderer::headless(16, 16) else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Unmultisampled, straight to a colour the picture is read back as.
    renderer.set_msaa(1);
    let layout = Layout::new(&BTreeMap::new()).expect("nothing fits");
    let slots = [CustomSlot::picture("a"), CustomSlot::layers("b", 3)];
    let compose = |source: &str| {
        let source =
            compose_surface(source, &layout, &slots, SurfaceLighting::Unlit).expect("composes");
        CustomShading {
            shader: Arc::new(SurfaceShader::unchecked(source)),
            block: [0; crate::material::BLOCK_SIZE],
        }
    };
    let refused = compose(
        "@group(1) @binding(16) var extra: texture_2d<f32>;\nfn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.base_color = textureSample(extra, surface_sampler, in.uv).rgb;\n    return s;\n}\n",
    );
    let red = StandardSurface {
        base_color: [1.0, 0.0, 0.0, 1.0],
        ..StandardSurface::UNLIT
    };
    let material = renderer.custom_surface_material(&red, &SurfaceTextures::NONE, Some(&refused));
    assert!(refused.shader.slots().is_layered(1), "a group of its own");
    let (device, queue) = (
        renderer.context().device().clone(),
        renderer.context().queue().clone(),
    );
    let vertices = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| Vertex3D {
        position: [x * 8.0, y * 8.0, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
    });
    let mesh = MeshData3D {
        vertices: vertices.to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        ..MeshData3D::default()
    };
    let mesh = Mesh3D::new(&device, &queue, "wall", &mesh).expect("a mesh");
    let at = glam::Affine3A::from_translation(glam::Vec3::new(0.0, 0.0, -2.0));
    let instances = [Instance3D::new(at, [1.0; 4]).expect("placed")];
    let draws = [MeshDraw3D {
        mesh: &mesh,
        material: &material,
        instances: 0..1,
        winding: Winding::CounterClockwise,
        skin: None,
    }];
    let scene = Scene3D {
        view: View3D::perspective(glam::Affine3A::IDENTITY, 1.0, 1.0, 0.1, None),
        instances: &instances,
        draws: &draws,
        particles: crate::render3d::ParticleDraws3D::NONE,
        decals: crate::render3d::Decals3D::NONE,
        clear: wgpu::Color::BLACK,
        lighting: Lighting3D::DARK,
        time: 0.0,
        casters: ShadowCasters3D::NONE,
        environment: None,
        overlay: Overlay3D::NONE,
        skins: &[],
    };
    let format = renderer.context().format();
    let target = crate::RenderTarget::new(&device, "refused", format, 16, 16, Default::default());
    // Bound with the standard's own layout, the draw would be a
    // validation error — a panic, on a headless device.
    renderer.render_3d_into(&target, &scene, &Look3D::NEUTRAL, crate::Layer::EMPTY);
    let pixels = crate::read_rgba8(renderer.context(), target.texture(), 16, 16).expect("read");
    assert_eq!(pixels[..3], [255, 0, 0], "its standard block");
    assert_eq!(renderer.context().uncaptured_errors(), 0);
}
