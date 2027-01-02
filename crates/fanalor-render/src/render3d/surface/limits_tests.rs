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

/// What a surface of two arrays, a picture and another array samples.
const SLOTS: [CustomSlot<'_>; CUSTOM_TEXTURES] = [
    CustomSlot::layers("a", 8),
    CustomSlot::layers("b", 2),
    CustomSlot::picture("c"),
    CustomSlot::layers("d", 1),
];

/// A shader that reads everything a surface can: the standard block, the
/// lights, the shadows, the sky and the textures of its own, and in the
/// vertex stage every texture there is to read.
fn greedy() -> Arc<SurfaceShader> {
    let of = |slot: &CustomSlot<'_>| slot.layers.map_or("", |_| ", 0");
    let own: String = SLOTS
        .iter()
        .map(|slot| {
            format!(
                "    s.base_color += textureSample({}, surface_sampler, in.uv{}).rgb;\n",
                slot.name,
                of(slot)
            )
        })
        .collect();
    let mine: String = SLOTS
        .iter()
        .map(|slot| {
            format!(
                "    by += textureSampleLevel({}, surface_sampler, in.uv{}, 0.0).rgb;\n",
                slot.name,
                of(slot)
            )
        })
        .collect();
    let moved: String = [
        "base_color_texture",
        "metallic_roughness_texture",
        "normal_texture",
        "occlusion_texture",
        "emissive_texture",
    ]
    .map(|n| format!("    by += textureSampleLevel({n}, surface_sampler, in.uv, 0.0).rgb;\n"))
    .concat();
    let source = format!(
        "fn surface(in: SurfaceInput) -> Surface {{\n    var s = standard_surface(in);\n{own}    return s;\n}}\nfn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    var by = vec3<f32>(0.0);\n{mine}{moved}    return by * 0.001;\n}}\n"
    );
    let layout = Layout::new(&BTreeMap::new()).expect("nothing fits");
    let composed =
        compose_surface(&source, &layout, &SLOTS, SurfaceLighting::Lit).expect("composes");
    Arc::new(SurfaceShader::new(composed, SLOTS.len()).unwrap_or_else(|e| panic!("{e}")))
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
    // Layers or pictures, a slot is one texture.
    let mut made = Vec::new();
    for layered in 0..=CUSTOM_TEXTURES {
        let slots = OwnSlots::first(layered);
        made.push((
            "main, depth",
            entries::frame(),
            slots,
            [9, 1, 3],
            [13, 3, 5],
        ));
        let shadow = entries::shadow_frame();
        made.push(("shadow, ID", shadow, slots, [9, 1, 3], [9, 1, 3]));
    }
    for (what, frame, slots, in_vertex, in_fragment) in made {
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
}

#[test]
fn a_shader_reading_all_there_is_reads_thirteen_in_the_fragment_and_nine_in_the_vertex() {
    let shader = greedy();
    let read = |name: &str| textures_read(shader.source(), name);
    assert_eq!(read("fs_opaque"), 13);
    // The sun's shadow and the lamps' tiles are layers of one of them.
    let depths = shader.source().matches(": texture_depth_2d_array;").count();
    assert_eq!(depths, 1);
    assert_eq!(read("vs_main"), 9);
    // GL counts both stages of a program together: 32 units on WebGL2
    // (GLES 3.0's MAX_COMBINED_TEXTURE_IMAGE_UNITS).
    assert!(read("fs_opaque") + read("vs_main_skinned") <= 32);
}

/// How many textures entry point `entry` of `source` reads.
fn textures_read(source: &str, entry: &str) -> usize {
    let module = naga::front::wgsl::parse_str(source).expect("parses");
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .expect("valid");
    let index = module
        .entry_points
        .iter()
        .position(|e| e.name == entry)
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

/// Every variant of `shader` and of the standard its draws fall back on,
/// made by `bank`, none of them refused.
fn every_variant(device: &wgpu::Device, bank: &mut SurfaceBank, shader: &Arc<SurfaceShader>) {
    bank.begin();
    for vertex in [SurfaceVertex::Plain, SurfaceVertex::Skinned] {
        for alpha in [AlphaClass::Opaque, AlphaClass::Mask, AlphaClass::Blend] {
            let key = SurfaceKey {
                shader: shader.revision(),
                vertex,
                alpha,
                double_sided: false,
                winding: Winding::CounterClockwise,
                pass: bank.pass(),
            };
            bank.prepare(device, key, shader);
            // Its own, and the standard it would fall back on.
            assert_eq!(bank.len() % 2, 0, "{key:?}");
        }
    }
    assert!(!bank.is_broken(shader.revision()), "{:?}", bank.pass());
    assert_eq!(bank.len(), 12, "{:?}", bank.pass());
}

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[test]
fn every_variant_with_layers_is_made_on_a_device_with_webgl2_s_limits() {
    let Some((device, queue)) = webgl2_device() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let layouts = SurfaceLayouts::new(&device, &queue);
    let mut banks = [
        SurfaceBank::new(&device, &layouts, HDR, 1),
        SurfaceBank::shadow(&device, &layouts),
        SurfaceBank::depth(&device, &layouts),
        SurfaceBank::id(&device, &layouts, crate::render3d::PICK_FORMAT),
    ];
    let shader = greedy();
    for bank in &mut banks {
        every_variant(&device, bank, &shader);
    }
}

/// The shipped ground with eight layers and a picture of its own beside its
/// three textures, in a frame that lights it from two textures more than
/// there are now: what the lit stage has left once the sun's and the lamps'
/// shadows, which are layers of one texture, are read there.
#[test]
fn a_ground_of_eight_layers_leaves_two_textures_to_light_it_by() {
    let Some((device, queue)) = webgl2_device() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let uniforms: BTreeMap<String, crate::material::Uniform> = (0..8)
        .map(|i| format!("tiling_{i}"))
        .chain(["normal_scale".to_owned()])
        .map(|name| (name, crate::material::Uniform::Float(1.0)))
        .collect();
    let layout = Layout::new(&uniforms).expect("fits");
    let slots = [
        CustomSlot::layers("albedo", 8),
        CustomSlot::layers("normals", 8),
        CustomSlot::layers("weights", 2),
        CustomSlot::picture("wear"),
    ];
    let ground = include_str!("../../../../../assets/materials/ground.wgsl").replace(
        "    return s;",
        "    s.roughness *= textureSample(wear, surface_sampler, in.uv).r;\n    s.occlusion *= textureLoad(corners, vec2<i32>(in.position.xy), 0).r * textureLoad(atlas, vec2<i32>(in.position.xy), 1, 0);\n    return s;",
    );
    let source = format!(
        "@group(0) @binding(20) var atlas: texture_depth_2d_array;\n@group(0) @binding(21) var corners: texture_2d<f32>;\n{ground}"
    );
    let composed =
        compose_surface(&source, &layout, &slots, SurfaceLighting::Lit).expect("composes");
    assert_eq!(textures_read(&composed, "fs_opaque"), 15);
    // The two are no frame's yet, which the check says; the bank is given a
    // frame that has them.
    let shader = Arc::new(SurfaceShader::unchecked(composed));
    let mut frame = entries::frame();
    let more = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        },
        count: None,
    };
    let unfiltered = wgpu::TextureSampleType::Float { filterable: false };
    frame.extend([
        more(
            20,
            wgpu::TextureSampleType::Depth,
            wgpu::TextureViewDimension::D2Array,
        ),
        more(21, unfiltered, wgpu::TextureViewDimension::D2),
    ]);
    let groups = [frame.clone(), entries::material(shader.slots())];
    let [textures, samplers, _] = seen(&groups, wgpu::ShaderStages::FRAGMENT);
    assert_eq!((textures, samplers), (15, 3));
    let mut layouts = SurfaceLayouts::new(&device, &queue);
    layouts.frame = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("frame-with-two-more"),
        entries: &frame,
    });
    every_variant(
        &device,
        &mut SurfaceBank::new(&device, &layouts, HDR, 1),
        &shader,
    );
}
