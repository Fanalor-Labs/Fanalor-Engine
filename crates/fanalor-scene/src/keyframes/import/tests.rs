//! A model's animations played as clips: a rotating cube sampled against
//! glTF's own values, an instance of the model playing it, a crossfade and
//! a masked layer between two of its animations, looping from the import
//! settings, a reload taking a re-export, a save refused, and the channels
//! no path names said once.

use fanalor_assets::fanalor_gltf::{self, Channel, Limits};
use fanalor_assets::AssetPath;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::{rotation_apart, scratch_root, Scratch};

use super::super::{AnimationClips, Property};
use crate::ron_store::RonAssetError;

const MODEL: &str = "models/spinner.gltf";

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a valid path")
}

fn quarter_turns(k: f32, axis: Vec3) -> [f32; 4] {
    Quat::from_axis_angle(axis, k * std::f32::consts::FRAC_PI_2).to_array()
}

/// `Root` holding `Cube` (holding `Lid`) and two nodes both named `Twin`.
/// `Spin`: the cube a quarter turn about Y a second for four seconds
/// (linear), hopping up at 0.5 s (step) and swelling to 2 and back over
/// two seconds (cubic), a channel on the first twin and one on morph
/// weights. `Bob`: the root up a metre and back over two seconds, the cube
/// tipped to 90° about X and the lid to 45° about Z (linear). `speed`
/// scales the spin's turns: a re-export.
fn spinner(speed: f32) -> GltfBuilder {
    let mut b = GltfBuilder::new();
    b.add_node_json(r#"{"name":"Root","children":[1,3,4]}"#);
    b.add_node_json(r#"{"name":"Cube","children":[2]}"#);
    b.add_node_json(r#"{"name":"Lid","translation":[0,0.5,0]}"#);
    b.add_node_json(r#"{"name":"Twin"}"#);
    b.add_node_json(r#"{"name":"Twin"}"#);
    let four = b.add_scalars(&[0.0, 1.0, 2.0, 3.0, 4.0]);
    let turns: Vec<[f32; 4]> = (0..5)
        .map(|k| quarter_turns(k as f32 * speed, Vec3::Y))
        .collect();
    let turns = b.add_vec4(&turns);
    let hop_times = b.add_scalars(&[0.0, 0.5]);
    let hops = b.add_vec3(&[[0.0; 3], [0.0, 1.0, 0.0]]);
    let swell_times = b.add_scalars(&[0.0, 1.0, 2.0]);
    let swell = b.add_vec3(&[
        [0.0; 3], [1.0; 3], [3.0; 3], [-1.0; 3], [2.0; 3], [0.5; 3], [-2.0; 3], [1.0; 3], [0.0; 3],
    ]);
    let two = b.add_scalars(&[0.0, 1.0, 2.0]);
    let bob = b.add_vec3(&[[0.0; 3], [0.0, 1.0, 0.0], [0.0; 3]]);
    let tips = b.add_vec4(&[
        Quat::IDENTITY.to_array(),
        quarter_turns(0.5, Vec3::X),
        quarter_turns(1.0, Vec3::X),
    ]);
    let lid = b.add_vec4(&[
        Quat::IDENTITY.to_array(),
        quarter_turns(0.25, Vec3::Z),
        quarter_turns(0.5, Vec3::Z),
    ]);
    b.add_animation_json(format!(
        r#"{{"name":"Spin","samplers":[
            {{"input":{four},"output":{turns}}},
            {{"input":{hop_times},"output":{hops},"interpolation":"STEP"}},
            {{"input":{swell_times},"output":{swell},"interpolation":"CUBICSPLINE"}}],
          "channels":[
            {{"sampler":0,"target":{{"node":1,"path":"rotation"}}}},
            {{"sampler":1,"target":{{"node":1,"path":"translation"}}}},
            {{"sampler":2,"target":{{"node":1,"path":"scale"}}}},
            {{"sampler":1,"target":{{"node":3,"path":"translation"}}}},
            {{"sampler":1,"target":{{"node":1,"path":"weights"}}}}]}}"#
    ));
    b.add_animation_json(format!(
        r#"{{"name":"Bob","samplers":[
            {{"input":{two},"output":{bob}}},
            {{"input":{two},"output":{tips}}},
            {{"input":{two},"output":{lid}}}],
          "channels":[
            {{"sampler":0,"target":{{"node":0,"path":"translation"}}}},
            {{"sampler":1,"target":{{"node":1,"path":"rotation"}}}},
            {{"sampler":2,"target":{{"node":2,"path":"rotation"}}}}]}}"#
    ));
    b
}

fn write(root: &Scratch, speed: f32) -> String {
    let text = spinner(speed).to_gltf();
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join(MODEL), &text).expect("written");
    text
}

/// glTF's own channels, read from the same bytes: the reference.
fn reference(text: &str, animation: usize) -> Vec<Channel> {
    let mut none = |uri: &str, _: usize| -> Result<Vec<u8>, String> { Err(uri.to_owned()) };
    fanalor_gltf::animations(text.as_bytes(), &Limits::DEFAULT, &mut none)
        .expect("read")
        .animations[animation]
        .channels
        .clone()
}

#[test]
fn a_rotating_cubes_clip_samples_the_gltfs_values_at_its_keys_and_between() {
    let root = scratch_root();
    let text = write(&root, 1.0);
    let mut clips = AnimationClips::new(root.to_path_buf());
    let by_name = clips.load(&path(&format!("{MODEL}#Animation/Spin")));
    let by_index = clips.load(&path(&format!("{MODEL}#Animation0")));
    assert_eq!(
        clips.get(by_name),
        clips.get(by_index),
        "one clip, two names"
    );
    let clip = clips.get(by_name).clone();
    let targets: Vec<(&str, Property)> = clip
        .tracks
        .iter()
        .map(|t| (t.target.as_str(), t.property))
        .collect();
    assert_eq!(
        targets,
        [
            ("Import/Root/Cube", Property::Rotation3D),
            ("Import/Root/Cube", Property::Translation3D),
            ("Import/Root/Cube", Property::Scale3D),
        ],
        "the twin and the morph weights left out"
    );
    assert!(!clip.looping, "nothing says it loops");
    assert_eq!(clip.duration(), 4.0);

    let channels = reference(&text, 0);
    // Every key time, and 400 times between and past them.
    let times = (0..=420)
        .map(|i| i as f32 * 0.01)
        .chain([0.5, 1.0, 2.0, 3.0]);
    let mut worst = [0.0f32; 3];
    for t in times {
        let pose = clip.sample(t);
        let at = |p| pose.get("Import/Root/Cube", p).expect("held");
        let (
            super::super::Value::Quat(q),
            super::super::Value::Vec3(v),
            super::super::Value::Vec3(s),
        ) = (
            at(Property::Rotation3D),
            at(Property::Translation3D),
            at(Property::Scale3D),
        )
        else {
            panic!("the kinds")
        };
        let gltf_q = Quat::from_array(channels[0].sample(t));
        let gltf_v = channels[1].sample(t);
        let gltf_s = channels[2].sample(t);
        worst[0] = worst[0].max(rotation_apart(q, gltf_q));
        worst[1] = worst[1].max(
            (v - Vec3::new(gltf_v[0], gltf_v[1], gltf_v[2]))
                .abs()
                .max_element(),
        );
        worst[2] = worst[2].max(
            (s - Vec3::new(gltf_s[0], gltf_s[1], gltf_s[2]))
                .abs()
                .max_element(),
        );
    }
    assert!(worst[0] < 1e-4, "rotation {} rad off", worst[0]);
    assert_eq!(worst[1], 0.0, "a stepped hop is the file's, exactly");
    assert!(worst[2] < 1e-4, "cubic scale {} off", worst[2]);
    let scale_keys = clip.tracks[2].keys.len();
    assert!(
        (3..=2 * super::MAX_PIECES + 1).contains(&scale_keys),
        "the curve keyed as often as it bends: {scale_keys}"
    );
}

#[test]
fn looping_comes_from_the_import_settings_and_a_reload_takes_a_re_export() {
    let root = scratch_root();
    write(&root, 1.0);
    std::fs::write(
        root.join("models/spinner.gltf.import.ron"),
        r#"(looping: ["Spin"])"#,
    )
    .expect("written");
    let mut clips = AnimationClips::new(root.to_path_buf());
    let spin_path = path(&format!("{MODEL}#Animation/Spin"));
    let spin = clips.load(&spin_path);
    let bob = clips.load(&path(&format!("{MODEL}#Animation1")));
    assert!(clips.get(spin).looping && !clips.get(bob).looping);

    std::fs::write(root.join("models/spinner.gltf.import.ron"), "()").expect("written");
    assert!(clips.reload(&path("models/spinner.gltf.import.ron")));
    assert!(!clips.get(spin).looping, "the settings' change taken");

    // Re-exported at half the speed: under the same handle.
    let text = write(&root, 0.5);
    assert!(clips.reload(&path(MODEL)));
    let pose = clips.get(spin).sample(1.0);
    let Some(super::super::Value::Quat(q)) = pose.get("Import/Root/Cube", Property::Rotation3D)
    else {
        panic!("held")
    };
    let gltf_q = Quat::from_array(reference(&text, 0)[0].sample(1.0));
    assert!(rotation_apart(q, gltf_q) < 1e-4);
    assert!(
        rotation_apart(q, Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)) < 1e-4,
        "an eighth of a turn a second now"
    );
    assert!(!clips.reload(&path("models/other.gltf")), "not read");

    let refused = clips
        .save(&spin_path)
        .expect_err("a model is its exporter's");
    assert!(matches!(refused, RonAssetError::Imported(_)), "{refused}");
    assert!(clips.write(&spin_path, clips.get(spin)).is_err());
    assert!(clips.is_imported(&spin_path));
}

#[test]
fn channels_no_path_names_are_said_once_a_read() {
    let root = scratch_root();
    write(&root, 1.0);
    let mut clips = AnimationClips::new(root.to_path_buf());
    let model = path(MODEL);
    // A menu asks before anything plays: the file is read for it.
    let (at, importer) = clips.importer_mut();
    let listed = importer.read_animations_of(at, &model);
    assert_eq!(listed.len(), 2);
    clips.load(&path(&format!("{MODEL}#Animation0")));
    clips.load(&path(&format!("{MODEL}#Animation1")));
    let said = |clips: &AnimationClips| {
        let mut lines: Vec<String> = clips.importer().warned[&model].iter().cloned().collect();
        lines.sort();
        lines
    };
    let lines = said(&clips);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains("morph target"), "{lines:?}");
    assert!(
        lines[1].contains("cannot name") && lines[1].ends_with("(1×)"),
        "{lines:?}"
    );
    assert_eq!(
        clips.importer().animations_of(&model),
        [
            path("models/spinner.gltf#Animation/Spin"),
            path("models/spinner.gltf#Animation/Bob")
        ]
    );
    // A missing animation is said by name, with what there is.
    let missing = clips.load(&path(&format!("{MODEL}#Animation/Run")));
    assert!(clips.get(missing).is_empty());
    assert!(clips.reload(&model));
    assert_eq!(said(&clips), lines, "the reload said nothing new");
}

mod convert;
mod play;
mod reading;
mod renamed;
