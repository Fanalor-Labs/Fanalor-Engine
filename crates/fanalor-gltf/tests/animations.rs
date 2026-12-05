//! Animations read from files the tests write: a rotating cube's channels
//! and their keys, each interpolation sampled as glTF says, and the
//! channels left out — morph weights, a target `gltf-json` does not know,
//! counts that do not pair up — counted once, with the meshes still read.

use fanalor_gltf::{
    animations, parse, AnimationFile, ChannelTarget, GltfError, Interpolation, Limits,
};
use fanalor_testkit::gltf::GltfBuilder;

fn no_files(uri: &str, _allowed: usize) -> Result<Vec<u8>, String> {
    panic!("nothing should be fetched, but {uri} was")
}

fn read(bytes: &[u8]) -> Result<AnimationFile, GltfError> {
    animations(bytes, &Limits::DEFAULT, &mut no_files)
}

/// A cube (a quad stands in) named `Cube` under `Root`, and `Spin`: a
/// quarter turn about Y each second for four seconds, linear; a hop up
/// and back, stepped; and a swell of its scale, cubic.
fn rotating_cube() -> GltfBuilder {
    let mut builder = GltfBuilder::new();
    let mesh = builder.add_quad(None);
    builder.add_node_json(r#"{"name":"Root","children":[2]}"#);
    builder.add_node_json(format!(r#"{{"name":"Cube","mesh":{mesh}}}"#));
    // add_quad made node 0 ("Quad"); the cube is node 2, under node 1.
    let times = builder.add_scalars(&[0.0, 1.0, 2.0, 3.0, 4.0]);
    let quarter = |k: f32| {
        let half = k * std::f32::consts::FRAC_PI_4;
        [0.0, half.sin(), 0.0, half.cos()]
    };
    let turns = builder.add_vec4(&[
        quarter(0.0),
        quarter(1.0),
        quarter(2.0),
        quarter(3.0),
        quarter(4.0),
    ]);
    let hop_times = builder.add_scalars(&[0.0, 0.5]);
    let hops = builder.add_vec3(&[[0.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let swell_times = builder.add_scalars(&[0.0, 2.0]);
    let swell = builder.add_vec3(&[
        [0.0; 3],
        [1.0; 3],
        [1.5, 1.5, 1.5],
        [0.0; 3],
        [2.0; 3],
        [0.0; 3],
    ]);
    builder.add_animation_json(format!(
        r#"{{"name":"Spin","samplers":[
            {{"input":{times},"output":{turns},"interpolation":"LINEAR"}},
            {{"input":{hop_times},"output":{hops},"interpolation":"STEP"}},
            {{"input":{swell_times},"output":{swell},"interpolation":"CUBICSPLINE"}}],
          "channels":[
            {{"sampler":0,"target":{{"node":2,"path":"rotation"}}}},
            {{"sampler":1,"target":{{"node":2,"path":"translation"}}}},
            {{"sampler":2,"target":{{"node":2,"path":"scale"}}}}]}}"#
    ));
    builder
}

#[test]
fn a_rotating_cubes_channels_are_read_with_their_keys() {
    let file = read(rotating_cube().to_gltf().as_bytes()).expect("read");
    assert_eq!(file.animations.len(), 1);
    let spin = &file.animations[0];
    assert_eq!(spin.name.as_deref(), Some("Spin"));
    assert_eq!(spin.channels.len(), 3);
    let turn = &spin.channels[0];
    assert_eq!(
        (turn.node, turn.target, turn.interpolation),
        (2, ChannelTarget::Rotation, Interpolation::Linear)
    );
    assert_eq!(turn.times, [0.0, 1.0, 2.0, 3.0, 4.0]);
    // Half way between a quarter and a half turn: three eighths.
    let q = turn.sample(1.5);
    let angle = 0.75 * std::f32::consts::FRAC_PI_2;
    assert!((q[1] - angle.sin()).abs() < 1e-6 && (q[3] - angle.cos()).abs() < 1e-6);
    let hop = &spin.channels[1];
    assert_eq!(hop.interpolation, Interpolation::Step);
    assert_eq!(hop.sample(0.49), [0.0; 4]);
    assert_eq!(hop.sample(0.5), [0.0, 1.0, 0.0, 0.0]);
    let swell = &spin.channels[2];
    assert_eq!(swell.interpolation, Interpolation::CubicSpline);
    assert_eq!(swell.values.len(), 6, "three values a key");
    assert_eq!(swell.value(1), [2.0, 2.0, 2.0, 0.0]);
    assert!(file.warnings.is_empty(), "{:?}", file.warnings);
    // The outline names the nodes the channels point at, and the clip.
    assert_eq!(file.outline.nodes[2].name.as_deref(), Some("Cube"));
    assert_eq!(file.outline.animations, vec![Some("Spin".to_owned())]);
}

#[test]
fn channels_this_engine_cannot_play_are_left_out_and_counted_once() {
    let mut builder = rotating_cube();
    let times = builder.add_scalars(&[0.0, 1.0]);
    let weights = builder.add_vec3(&[[0.0; 3], [1.0; 3]]);
    let short = builder.add_vec3(&[[0.0; 3]]);
    builder.add_animation_json(format!(
        r#"{{"name":"Odd","samplers":[
            {{"input":{times},"output":{weights}}},
            {{"input":{times},"output":{short}}},
            {{"input":{times},"output":{weights},"interpolation":"BEZIER"}}],
          "channels":[
            {{"sampler":0,"target":{{"node":2,"path":"weights"}}}},
            {{"sampler":0,"target":{{"node":2,"path":"pointer"}}}},
            {{"sampler":0,"target":{{"node":1,"path":"visibility"}}}},
            {{"sampler":2,"target":{{"node":1,"path":"translation"}}}},
            {{"sampler":1,"target":{{"node":2,"path":"translation"}}}},
            {{"sampler":0,"target":{{"node":1,"path":"translation"}}}}]}}"#
    ));
    let bytes = builder.to_gltf();
    let file = read(bytes.as_bytes()).expect("read, the odd channels left out");
    let odd = &file.animations[1];
    assert_eq!(odd.channels.len(), 1, "only the last pairs up");
    assert_eq!(odd.channels[0].node, 1);
    assert_eq!(file.warnings.len(), 3, "{:?}", file.warnings);
    assert!(
        file.warnings[0].contains("does not read") && file.warnings[0].ends_with("(3×)"),
        "{:?}",
        file.warnings
    );
    assert!(
        file.warnings[1].contains("morph target"),
        "{:?}",
        file.warnings
    );
    assert!(file.warnings[2].contains("pair up"), "{:?}", file.warnings);
    // The model itself still reads: its meshes are not held to the
    // animations' channels.
    let model = parse(bytes.as_bytes(), &Limits::DEFAULT, &mut no_files).expect("meshes read");
    assert_eq!(model.meshes.len(), 1);
}

#[test]
fn an_animation_past_the_caps_or_off_its_buffer_is_refused() {
    let bytes = rotating_cube().to_gltf();
    let few_keys = Limits {
        animation_keys: 12,
        ..Limits::DEFAULT
    };
    let e = animations(bytes.as_bytes(), &few_keys, &mut no_files).expect_err("over");
    assert!(e.to_string().contains("animation keys"), "{e}");
    let one = Limits {
        animations: 0,
        ..Limits::DEFAULT
    };
    let e = animations(bytes.as_bytes(), &one, &mut no_files).expect_err("over");
    assert!(e.to_string().contains("animation count"), "{e}");

    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"name":"A"}"#);
    let times = builder.add_accessor_json(
        r#"{"bufferView":0,"componentType":5126,"count":400,"type":"SCALAR","min":[0],"max":[1]}"#,
    );
    builder.add_view(&[0; 8]);
    let values = builder.add_vec3(&[[0.0; 3], [1.0; 3]]);
    builder.add_animation_json(format!(
        r#"{{"samplers":[{{"input":{times},"output":{values}}}],
          "channels":[{{"sampler":0,"target":{{"node":0,"path":"translation"}}}}]}}"#
    ));
    let e = read(builder.to_gltf().as_bytes()).expect_err("past its view");
    assert!(matches!(e, GltfError::Accessor { .. }), "{e}");
}

#[test]
fn times_that_go_back_lose_their_channel() {
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"name":"A"}"#);
    let times = builder.add_scalars(&[0.0, 2.0, 1.0]);
    let values = builder.add_vec3(&[[0.0; 3], [1.0; 3], [2.0; 3]]);
    builder.add_animation_json(format!(
        r#"{{"samplers":[{{"input":{times},"output":{values}}}],
          "channels":[{{"sampler":0,"target":{{"node":0,"path":"scale"}}}}]}}"#
    ));
    let file = read(builder.to_gltf().as_bytes()).expect("read");
    assert!(file.animations[0].channels.is_empty());
    assert_eq!(file.animations[0].name, None);
    assert!(file.warnings[0].contains("go back"), "{:?}", file.warnings);
}

#[test]
fn a_channel_on_a_node_the_file_has_not_is_left_out_not_panicked_on() {
    let mut builder = rotating_cube();
    let times = builder.add_scalars(&[0.0, 1.0]);
    let values = builder.add_vec3(&[[0.0; 3], [1.0; 3]]);
    builder.add_animation_json(format!(
        r#"{{"name":"Stray","samplers":[{{"input":{times},"output":{values}}}],
          "channels":[
            {{"sampler":0,"target":{{"node":99,"path":"scale"}}}},
            {{"sampler":0,"target":{{"node":1,"path":"scale"}}}}]}}"#
    ));
    let bytes = builder.to_gltf();
    let file = read(bytes.as_bytes()).expect("read, the stray channel left out");
    let stray = &file.animations[1];
    assert_eq!(stray.channels.len(), 1);
    assert_eq!(stray.channels[0].node, 1);
    assert_eq!(file.warnings.len(), 1, "{:?}", file.warnings);
    assert!(
        file.warnings[0].contains("no such node") && file.warnings[0].ends_with("(1×)"),
        "{:?}",
        file.warnings
    );
    let model = parse(bytes.as_bytes(), &Limits::DEFAULT, &mut no_files).expect("meshes read");
    assert_eq!(model.meshes.len(), 1);
}

#[test]
fn values_that_are_not_finite_lose_their_channel() {
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"name":"A"}"#);
    let times = builder.add_scalars(&[0.0, 1.0]);
    let nan = builder.add_vec3(&[[0.0; 3], [f32::NAN, 0.0, 0.0]]);
    let inf = builder.add_vec4(&[[0.0, 0.0, 0.0, 1.0], [0.0, f32::INFINITY, 0.0, 1.0]]);
    let fine = builder.add_vec3(&[[0.0; 3], [1.0; 3]]);
    builder.add_animation_json(format!(
        r#"{{"samplers":[
            {{"input":{times},"output":{nan}}},
            {{"input":{times},"output":{inf},"interpolation":"STEP"}},
            {{"input":{times},"output":{fine}}}],
          "channels":[
            {{"sampler":0,"target":{{"node":0,"path":"scale"}}}},
            {{"sampler":1,"target":{{"node":0,"path":"rotation"}}}},
            {{"sampler":2,"target":{{"node":0,"path":"translation"}}}}]}}"#
    ));
    let file = read(builder.to_gltf().as_bytes()).expect("read");
    let channels = &file.animations[0].channels;
    assert_eq!(channels.len(), 1, "the finite one");
    assert_eq!(channels[0].target, ChannelTarget::Translation);
    assert_eq!(file.warnings.len(), 1, "{:?}", file.warnings);
    assert!(
        file.warnings[0].contains("not finite") && file.warnings[0].ends_with("(2×)"),
        "{:?}",
        file.warnings
    );
}

#[test]
fn a_key_time_said_twice_loses_its_channel() {
    // glTF's times strictly increase: two keys at one time is no curve.
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"name":"A"}"#);
    let times = builder.add_scalars(&[0.0, 1.0, 1.0]);
    let values = builder.add_vec3(&[[0.0; 3], [1.0; 3], [2.0; 3]]);
    builder.add_animation_json(format!(
        r#"{{"samplers":[{{"input":{times},"output":{values}}}],
          "channels":[{{"sampler":0,"target":{{"node":0,"path":"scale"}}}}]}}"#
    ));
    let file = read(builder.to_gltf().as_bytes()).expect("read");
    assert!(file.animations[0].channels.is_empty());
    assert!(file.warnings[0].contains("go back"), "{:?}", file.warnings);
}
