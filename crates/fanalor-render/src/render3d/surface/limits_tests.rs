//! What every surface pipeline binds, counted against what WebGL2 and
//! WebGPU guarantee a shader stage: by the layouts' entries, then on a
//! device that has no more than WebGL2's limits.

use std::collections::BTreeMap;
use std::sync::Arc;

use wgpu::naga;

use super::layouts::entries;
use super::slots::OwnSlots;
use super::*;
use crate::material::Layout;
use crate::render3d::Winding;

const NAMES: [&str; MAX_CUSTOM_TEXTURES] = ["a", "b", "c", "d", "e", "f", "g", "h"];

/// A shader that reads everything a surface can: the standard block, the
/// lights, the shadows, the sky and `count` textures of its own, and in
/// the vertex stage every texture there is to read.
fn greedy(count: usize) -> Arc<SurfaceShader> {
    let names = &NAMES[..count];
    let own: String = names
        .iter()
        .map(|n| format!("    s.base_color += textureSample({n}, surface_sampler, in.uv).rgb;\n"))
        .collect();
    let moved: String = names
        .iter()
        .copied()
        .chain([
            "base_color_texture",
            "metallic_roughness_texture",
            "normal_texture",
            "occlusion_texture",
            "emissive_texture",
        ])
        .map(|n| format!("    by += textureSampleLevel({n}, surface_sampler, in.uv, 0.0).rgb;\n"))
        .collect();
    let source = format!(
        "fn surface(in: SurfaceInput) -> Surface {{\n    var s = standard_surface(in);\n{own}    return s;\n}}\nfn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    var by = vec3<f32>(0.0);\n{moved}    return by * 0.001;\n}}\n"
    );
    let layout = Layout::new(&BTreeMap::new()).expect("nothing fits");
    let composed =
        compose_surface(&source, &layout, names, SurfaceLighting::Lit).expect("composes");
    Arc::new(SurfaceShader::new(composed, count).unwrap_or_else(|e| panic!("{e}")))
}

/// The sampled textures, samplers and uniform blocks `stage` sees through
/// `groups`: what wgpu counts a pipeline layout by, read or not.
fn seen(groups: &[Vec<wgpu::BindGroupLayoutEntry>], stage: wgpu::ShaderStages) -> [u32; 3] {
    let mut counts = [0; 3];
    for entry in groups.iter().flatten() {
        if entry.visibility.contains(stage) {
            let kind = match entry.ty {
                wgpu::BindingType::Texture { .. } => 0,
                wgpu::BindingType::Sampler(_) => 1,
                wgpu::BindingType::Buffer { .. } => 2,
                _ => panic!("a surface binds no {:?}", entry.ty),
            };
            counts[kind] += 1;
        }
    }
    counts
}

#[test]
fn every_variant_binds_within_what_a_stage_is_guaranteed() {
    let vertex = wgpu::ShaderStages::VERTEX;
    let fragment = wgpu::ShaderStages::FRAGMENT;
    // [textures, samplers, uniform blocks] a stage, each variant counted
    // plain; a skin adds its palette, a block of the vertex stage's.
    for (what, frame, slots, in_vertex, in_fragment) in [
        (
            "main",
            entries::frame(),
            OwnSlots::Four,
            [9, 1, 3],
            [12, 3, 4],
        ),
        (
            "main",
            entries::frame(),
            OwnSlots::Eight,
            [13, 1, 3],
            [16, 3, 4],
        ),
        (
            "shadow, ID",
            entries::shadow_frame(),
            OwnSlots::Four,
            [9, 1, 3],
            [9, 1, 3],
        ),
        (
            "shadow, ID",
            entries::shadow_frame(),
            OwnSlots::Eight,
            [13, 1, 3],
            [13, 1, 3],
        ),
    ] {
        let plain = [frame.clone(), entries::material(slots)];
        let skinned = [frame, entries::material(slots), entries::skin()];
        assert_eq!(seen(&plain, vertex), in_vertex, "{what} {slots:?}");
        assert_eq!(seen(&plain, fragment), in_fragment, "{what} {slots:?}");
        let [textures, samplers, blocks] = in_vertex;
        assert_eq!(seen(&skinned, vertex), [textures, samplers, blocks + 1]);
        assert_eq!(seen(&skinned, fragment), in_fragment);
        for limits in [
            wgpu::Limits::downlevel_webgl2_defaults(),
            wgpu::Limits::defaults(),
        ] {
            for stage in [vertex, fragment] {
                let [textures, samplers, blocks] = seen(&skinned, stage);
                assert!(textures <= limits.max_sampled_textures_per_shader_stage);
                assert!(samplers <= limits.max_samplers_per_shader_stage);
                assert!(blocks <= limits.max_uniform_buffers_per_shader_stage);
            }
        }
    }
    // Eight is the most: the main pass's fragment stage has no other.
    let [textures, ..] = seen(
        &[entries::frame(), entries::material(OwnSlots::Eight)],
        fragment,
    );
    assert_eq!(
        textures,
        wgpu::Limits::downlevel_webgl2_defaults().max_sampled_textures_per_shader_stage
    );
}

#[test]
fn an_eight_texture_shader_reads_sixteen_in_the_fragment_and_thirteen_in_the_vertex() {
    let shader = greedy(MAX_CUSTOM_TEXTURES);
    let module = naga::front::wgsl::parse_str(shader.source()).expect("parses");
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .expect("valid");
    let read = |name: &str| {
        let index = module
            .entry_points
            .iter()
            .position(|e| e.name == name)
            .expect("an entry point");
        let used = info.get_entry_point(index);
        module
            .global_variables
            .iter()
            .filter(|(handle, global)| {
                !used[*handle].is_empty()
                    && matches!(module.types[global.ty].inner, naga::TypeInner::Image { .. })
            })
            .count()
    };
    assert_eq!(read("fs_opaque"), 16);
    assert_eq!(read("vs_main"), 13);
    // GL counts both stages of a program together: 32 units on WebGL2
    // (GLES 3.0's MAX_COMBINED_TEXTURE_IMAGE_UNITS).
    assert!(read("fs_opaque") + read("vs_main_skinned") <= 32);
}

/// A device with WebGL2's limits and not one binding more.
fn webgl2_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let _opening = crate::device_open::opening();
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("webgl2-limits"),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults(),
        ..Default::default()
    }))
    .ok()
}

#[test]
fn every_variant_of_eight_textures_is_made_on_a_device_with_webgl2_s_limits() {
    let Some((device, queue)) = webgl2_device() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let layouts = SurfaceLayouts::new(&device, &queue);
    let mut banks = [
        SurfaceBank::new(&device, &layouts, wgpu::TextureFormat::Rgba8Unorm, 1),
        SurfaceBank::shadow(&device, &layouts),
        SurfaceBank::id(&device, &layouts, crate::render3d::PICK_FORMAT),
    ];
    let eight = greedy(MAX_CUSTOM_TEXTURES);
    let mut made = 0;
    for bank in &mut banks {
        bank.begin();
        for vertex in [SurfaceVertex::Plain, SurfaceVertex::Skinned] {
            for alpha in [AlphaClass::Opaque, AlphaClass::Mask, AlphaClass::Blend] {
                let key = SurfaceKey {
                    shader: eight.revision(),
                    vertex,
                    alpha,
                    double_sided: false,
                    winding: Winding::CounterClockwise,
                    pass: bank.pass(),
                };
                bank.prepare(&device, key, &eight);
                made += 1;
                // Its own, and the standard it would fall back on.
                assert_eq!(bank.len() % 2, 0, "{key:?}");
            }
        }
        assert!(!bank.is_broken(eight.revision()), "{:?}", bank.pass());
        assert_eq!(bank.len(), 12, "{:?}", bank.pass());
    }
    assert_eq!(made, 18);
}
