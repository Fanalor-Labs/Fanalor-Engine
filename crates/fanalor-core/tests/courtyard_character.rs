//! The courtyard sample's character (stage 160): the file shipped under
//! `games/courtyard/assets/models/` is what `fanalor-testkit`'s generator
//! writes, and it imports through the engine's model import — a skinned
//! body on eleven joints, and `Idle`, `Walk` and `Run` as looping clips
//! reached by `#Animation/Name`, walking and running at different
//! cadences.
//!
//! `regenerate_the_courtyard_character` writes the model and its import
//! settings and is `#[ignore]`d: a test run must not rewrite the tree.

use std::path::PathBuf;

use fanalor_assets::fanalor_gltf::{self, Limits};
use fanalor_assets::{AssetPath, ModelImport};
use fanalor_core::App;
use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_scene::keyframes::{AnimationClip, AnimationClips, Property, Value};
use fanalor_scene::{AnimationPlayer, Name, Skin3D, Transform3D};
use fanalor_testkit::gltf::{
    GltfBuilder, CHARACTER_HEIGHT, CHARACTER_WALK_SECONDS, IDLE_SECONDS, RUN_SECONDS,
};

const MODEL: &str = "models/character.gltf";
const JOINTS: [&str; 11] = [
    "Hips",
    "Spine",
    "Head",
    "UpperArmL",
    "ForearmL",
    "UpperArmR",
    "ForearmR",
    "ThighL",
    "ShinL",
    "ThighR",
    "ShinR",
];

fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../games/courtyard/assets")
}

fn character_gltf() -> String {
    let mut builder = GltfBuilder::new();
    builder.add_character();
    builder.to_gltf()
}

/// Its import settings: the three clips loop (glTF says nothing of it).
fn character_import() -> String {
    let settings = ModelImport {
        looping: ["Idle", "Walk", "Run"].map(String::from).into(),
        ..ModelImport::default()
    };
    settings.file_text().expect("valid settings")
}

fn model() -> AssetPath {
    AssetPath::new(MODEL).expect("a valid path")
}

#[test]
#[ignore = "writes into the working tree; run with --ignored to regenerate"]
fn regenerate_the_courtyard_character() {
    let assets = assets_dir();
    std::fs::create_dir_all(assets.join("models")).expect("the folder is made");
    std::fs::write(assets.join(MODEL), character_gltf()).expect("the model is written");
    let settings = ModelImport::path_for(&model());
    std::fs::write(assets.join(settings.as_str()), character_import())
        .expect("the settings are written");
}

#[test]
fn the_shipped_character_is_what_the_generator_writes() {
    let shipped = std::fs::read_to_string(assets_dir().join(MODEL)).expect("shipped");
    assert_eq!(
        shipped,
        character_gltf(),
        "run regenerate_the_courtyard_character"
    );
    assert!(
        (4 * 1024..64 * 1024).contains(&shipped.len()),
        "small: {} bytes",
        shipped.len()
    );
    let mut no_files = |uri: &str, _: usize| -> Result<Vec<u8>, String> {
        Err(format!("{uri}: the character's buffer is inside it"))
    };
    let read =
        fanalor_gltf::parse(shipped.as_bytes(), &Limits::DEFAULT, &mut no_files).expect("parses");
    assert!(read.warnings.is_empty(), "{:?}", read.warnings);
    assert_eq!(read.skins.len(), 1);
    assert_eq!(read.skins[0].joints.len(), JOINTS.len());
    let clips = fanalor_gltf::animations(shipped.as_bytes(), &Limits::DEFAULT, &mut no_files)
        .expect("its animations read");
    assert!(clips.warnings.is_empty(), "{:?}", clips.warnings);
    let names: Vec<Option<&str>> = clips.animations.iter().map(|a| a.name.as_deref()).collect();
    assert_eq!(names, [Some("Idle"), Some("Walk"), Some("Run")]);
    for clip in &clips.animations {
        assert_eq!(
            clip.channels.len(),
            JOINTS.len() + 1,
            "every joint and the hips' height"
        );
    }

    let settings = ModelImport::path_for(&model());
    let shipped = std::fs::read_to_string(assets_dir().join(settings.as_str())).expect("shipped");
    assert_eq!(
        shipped,
        character_import(),
        "run regenerate_the_courtyard_character"
    );
}

fn named(world: &World, name: &str) -> Vec<fanalor_ecs::Entity> {
    world
        .query::<Name>()
        .filter(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .collect()
}

#[test]
fn the_character_imports_skinned_on_its_eleven_joints() {
    let mut app = App::default().with_asset_root(assets_dir());
    let instance = app
        .spawn(&model(), Transform3D::default())
        .expect("the character spawns");
    let world = &app.world;
    let root = instance.root().expect("one root");
    let player = world
        .get::<AnimationPlayer>(root)
        .expect("a model with animations gets a player");
    assert!(!player.playing, "stopped until a game plays it");

    for joint in JOINTS {
        assert_eq!(named(world, joint).len(), 1, "{joint} is an entity");
    }
    let skins: Vec<&Skin3D> = world.query::<Skin3D>().map(|(_, s)| s).collect();
    assert_eq!(skins.len(), 3, "a skinned part per material");
    for skin in skins {
        assert_eq!(skin.joints.len(), 11);
        assert!(skin.joints.len() < 256);
        let leaves: Vec<&str> = skin
            .joints
            .iter()
            .map(|path| path.rsplit('/').next().expect("a name"))
            .collect();
        assert_eq!(leaves, JOINTS);
        // Bound where the joints stand: the head's at 1.46 m.
        assert!((skin.inverse_binds[2][13] + 1.46).abs() < 1e-6);
    }
    let head = named(world, "Head")[0];
    let at = fanalor_scene::hierarchy::world_matrix_3d(world, head).translation;
    assert!((at.y - 1.46).abs() < 1e-5, "the head joint at {at}");
    assert!(CHARACTER_HEIGHT > at.y);
}

/// Its clip `name`, as a player names it.
fn clip(clips: &mut AnimationClips, name: &str) -> AnimationClip {
    let path = AssetPath::new(&format!("{MODEL}#Animation/{name}")).expect("a valid path");
    let handle = clips.load(&path);
    clips.get(handle).clone()
}

/// `joint`'s turn in `clip` at `time`, about X, in degrees.
fn pitch(clip: &AnimationClip, joint: &str, time: f32) -> f32 {
    let track = clip
        .tracks
        .iter()
        .find(|t| t.property == Property::Rotation3D && t.target.ends_with(joint))
        .unwrap_or_else(|| panic!("{joint} is keyed"));
    let Some(Value::Quat(turn)) = track.sample(time) else {
        panic!("{joint} turns");
    };
    let (axis, angle) = turn.to_axis_angle();
    let signed = if axis.dot(Vec3::X) < 0.0 {
        -angle
    } else {
        angle
    };
    signed.to_degrees()
}

#[test]
fn idle_walk_and_run_loop_at_their_cadences() {
    let mut clips = AnimationClips::new(assets_dir());
    let idle = clip(&mut clips, "Idle");
    let walk = clip(&mut clips, "Walk");
    let run = clip(&mut clips, "Run");
    for (clip, seconds, name) in [
        (&idle, IDLE_SECONDS, "Idle"),
        (&walk, CHARACTER_WALK_SECONDS, "Walk"),
        (&run, RUN_SECONDS, "Run"),
    ] {
        assert!(!clip.is_empty(), "{name} is read");
        assert!(clip.looping, "{name} loops");
        assert!(
            (clip.duration() - seconds).abs() < 1e-4,
            "{name} lasts {}",
            clip.duration()
        );
        // Every joint keyed, and the hips' height: a blend never strands
        // a joint where another clip left it.
        let turned = clip
            .tracks
            .iter()
            .filter(|t| t.property == Property::Rotation3D)
            .count();
        assert_eq!(turned, 11, "{name}");
        // Seamless: the end is the start.
        for joint in JOINTS {
            let (start, end) = (pitch(clip, joint, 0.0), pitch(clip, joint, seconds));
            assert!(
                (start - end).abs() < 0.01,
                "{name} {joint}: {start} vs {end}"
            );
        }
    }

    // A stride each: the left thigh forward at the start, back at half
    // way. Walk strides once a second (two steps a second), Run in 0.6 s
    // (3⅓) and further.
    let swing = |clip: &AnimationClip| {
        let half = clip.duration() / 2.0;
        pitch(clip, "ThighL", half) - pitch(clip, "ThighL", 0.0)
    };
    assert!((swing(&walk) - 50.0).abs() < 0.1, "walk {}", swing(&walk));
    assert!((swing(&run) - 90.0).abs() < 0.1, "run {}", swing(&run));
    let cadence = |clip: &AnimationClip| 2.0 / clip.duration();
    assert!(
        cadence(&run) > 1.5 * cadence(&walk),
        "run {} steps/s against walk {}",
        cadence(&run),
        cadence(&walk)
    );
    // Idle stands: the thighs barely move.
    let still = (0..=20)
        .map(|i| pitch(&idle, "ThighL", i as f32 * 0.1).abs())
        .fold(0.0_f32, f32::max);
    assert!(still < 2.0, "idle thigh {still}°");
    // Run leans in, Walk barely.
    assert!(pitch(&run, "Spine", 0.2) > 10.0);
    assert!(pitch(&walk, "Spine", 0.2) < 5.0);
}
