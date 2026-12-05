//! A model's animation through the engine's own frame, headless: the
//! model placed as a prefab, its root's player told to play, the cube
//! turning as the file says; a re-export reloaded under the same clip; and
//! a channel the engine cannot read said once, however often the file is
//! read again. Needs no GPU.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{AnimationPlayer, Name, Transform3D};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::{rotation_apart, scratch_root};

const MODEL: &str = "models/turntable.gltf";

/// `Root` holding `Cube`. `Spin`: the cube turning `speed` quarter turns a
/// second about Y for four seconds, linear, and a channel on a target
/// this engine does not read.
fn write_model(root: &Path, speed: f32) {
    let mut b = GltfBuilder::new();
    b.add_node_json(r#"{"name":"Root","children":[1]}"#);
    b.add_node_json(r#"{"name":"Cube"}"#);
    let times = b.add_scalars(&[0.0, 1.0, 2.0, 3.0, 4.0]);
    let turns: Vec<[f32; 4]> = (0..5)
        .map(|k| quarter_turns(k as f32 * speed).to_array())
        .collect();
    let turns = b.add_vec4(&turns);
    b.add_animation_json(format!(
        r#"{{"name":"Spin","samplers":[{{"input":{times},"output":{turns}}}],
          "channels":[
            {{"sampler":0,"target":{{"node":1,"path":"rotation"}}}},
            {{"sampler":0,"target":{{"node":1,"path":"shear"}}}}]}}"#
    ));
    let at = root.join(MODEL);
    std::fs::create_dir_all(at.parent().expect("a folder")).expect("folder");
    std::fs::write(at, b.to_gltf()).expect("written");
}

fn quarter_turns(k: f32) -> Quat {
    Quat::from_axis_angle(Vec3::Y, k * std::f32::consts::FRAC_PI_2)
}

fn named(session: &Headless, name: &str) -> Entity {
    session
        .world()
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn turn_of(session: &Headless, entity: Entity) -> Quat {
    session
        .world()
        .get::<Transform3D>(entity)
        .expect("a transform")
        .rotation
}

fn unread_said(session: &mut Headless) -> usize {
    session
        .take_logs()
        .into_iter()
        .filter(|l| {
            l.level == log::Level::Warn
                && l.message.contains(MODEL)
                && l.message.contains("does not read")
        })
        .count()
}

#[test]
fn a_placed_model_plays_its_animation_and_takes_a_re_export() {
    fanalor_core::logging::init(false);
    let root = scratch_root();
    write_model(&root, 1.0);
    let mut app = App::default().with_asset_root(root.to_path_buf());
    let model = AssetPath::new(MODEL).expect("valid");
    let instance = app.spawn(&model, Transform3D::default()).expect("spawned");
    let top = instance.root().expect("one root");
    let mut session = Headless::new(app);
    session.take_logs();
    let player = session
        .world_mut()
        .get_mut::<AnimationPlayer>(top)
        .expect("the model's own player");
    assert_eq!(
        player.clip.as_ref().map(AssetPath::as_str),
        Some("models/turntable.gltf#Animation/Spin")
    );
    assert!(!player.playing, "placed still");
    // What a game's tick does to start it.
    player.playing = true;
    let cube = named(&session, "Cube");

    // A second at 60 frames a second: a quarter turn.
    session.step(60, 1.0 / 60.0);
    let apart = rotation_apart(turn_of(&session, cube), quarter_turns(1.0));
    assert!(apart < 1e-3, "{apart} rad from a quarter turn");
    assert_eq!(unread_said(&mut session), 1, "said once, not a frame");

    // Re-exported at half the speed, reloaded as the watch would: a
    // second more is an eighth of a turn more, from where it is now.
    write_model(&root, 0.5);
    session.reload(&model);
    session.step(60, 1.0 / 60.0);
    let apart = rotation_apart(turn_of(&session, cube), quarter_turns(1.0));
    assert!(apart < 1e-3, "{apart} rad from two seconds at half speed");
    session.step(30, 1.0 / 60.0);
    let apart = rotation_apart(turn_of(&session, cube), quarter_turns(1.25));
    assert!(apart < 1e-3, "{apart} rad from two and a half seconds");
    assert_eq!(unread_said(&mut session), 0, "the re-read said nothing new");
}
