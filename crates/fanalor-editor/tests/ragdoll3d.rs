//! A ragdoll made in the editor, through the bridge, as a tool makes one:
//! Create ragdoll on the courtyard's character gives it eleven bones —
//! pelvis and chest boxes, the head's sphere, eight capsules — as one undo
//! entry the scene saves and opens again; in play the bridge switches it on
//! and the character falls, and Stop brings back the standing pose.
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored by
//! default. Under Xvfb with a software Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test ragdoll3d -- --ignored

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine;
use common::{call, launch, project_with, wait_for, WAIT};
use fanalor_bridge::{BridgeClient, Command, DragPoint};
use fanalor_scene::Ragdoll3D;
use fanalor_testkit::Scratch;
use serde_json::Value;

/// A floor, ten metres a side, its top at y = 0: what the character falls
/// on.
const YARD: &str = r#"(version: 2, entities: [
(id: "019fe500-0000-7000-8000-000000001771", components: {"Name": "Floor", "Transform3D": (translation:(0.0,-0.1,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(10.0,0.2,10.0)), "MeshInstance3D": (mesh:"builtin:cube",color:(0.3,0.3,0.35,1.0)), "Collider3D": (shape:Box(half_extents:(0.5,0.5,0.5)),offset:(0.0,0.0,0.0))})
])"#;

/// The joints of the courtyard's character, which the ragdoll moves.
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

/// A 3D project holding the courtyard's character and its import settings.
fn project(name: &str) -> (Scratch, PathBuf) {
    let (dir, assets) = project_with(name, YARD);
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/courtyard/assets/models");
    std::fs::create_dir_all(assets.join("models")).expect("models");
    for file in ["character.gltf", "character.gltf.import.ron"] {
        std::fs::copy(models.join(file), assets.join("models").join(file)).expect("the model");
    }
    std::fs::write(dir.join("editor.ron"), "(version: 1, default_view: D3)").expect("settings");
    (dir, assets)
}

fn status(client: &mut BridgeClient) -> Value {
    call(client, Command::Status)
}

/// Asks for the status until `until` holds, or `WAIT` passes.
fn status_until(client: &mut BridgeClient, until: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let status = status(client);
        if until(&status) || start.elapsed() > WAIT {
            return status;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Every entity of the open scene, as the bridge reads it.
fn entities(client: &mut BridgeClient) -> Vec<Value> {
    let read = call(client, Command::Read);
    read["entities"].as_array().expect("entities").clone()
}

/// The `Ragdoll3D` `entity` holds, as RON, if any.
fn ragdoll_of(client: &mut BridgeClient, entity: &str) -> Option<String> {
    entities(client)
        .into_iter()
        .find(|e| e["id"] == entity)
        .and_then(|e| e["components"][Ragdoll3D::NAME].as_str().map(str::to_owned))
}

/// Each joint's Transform3D, in [`JOINTS`] order.
fn pose(client: &mut BridgeClient) -> Vec<String> {
    let all = entities(client);
    JOINTS
        .iter()
        .map(|joint| {
            all.iter()
                .find(|e| e["name"] == *joint)
                .and_then(|e| e["components"]["Transform3D"].as_str())
                .unwrap_or_else(|| panic!("{joint} has a Transform3D"))
                .to_owned()
        })
        .collect()
}

/// How high the hips stand over the model's root, metres: their local
/// translation's y, the root's `Import` node standing at its origin.
fn hips_height(client: &mut BridgeClient) -> f32 {
    let hips = pose(client).swap_remove(0);
    let y = hips
        .split("translation:(")
        .nth(1)
        .and_then(|rest| rest.split(',').nth(1))
        .and_then(|y| y.parse().ok());
    y.unwrap_or_else(|| panic!("a translation: {hips}"))
}

/// How many bones of each shape a ragdoll's RON holds: boxes, spheres,
/// capsules.
fn shapes(ron: &str) -> (usize, usize, usize) {
    (
        ron.matches("shape:Box(").count(),
        ron.matches("shape:Sphere(").count(),
        ron.matches("shape:Capsule(").count(),
    )
}

/// The screenshot as RGBA rows.
fn screenshot(client: &mut BridgeClient) -> image::RgbaImage {
    let shot = call(client, Command::Screenshot);
    let png = base64::engine::general_purpose::STANDARD
        .decode(shot["png_base64"].as_str().expect("a png"))
        .expect("base64");
    image::load_from_memory(&png).expect("a png").to_rgba8()
}

/// The share of pixels that differ between two pictures by more than a
/// rounding's worth in any channel.
fn differing(a: &image::RgbaImage, b: &image::RgbaImage) -> f32 {
    assert_eq!(a.dimensions(), b.dimensions(), "the same window");
    let changed = a
        .pixels()
        .zip(b.pixels())
        .filter(|(p, q)| p.0.iter().zip(q.0).any(|(x, y)| x.abs_diff(y) > 8))
        .count();
    changed as f32 / (a.width() * a.height()).max(1) as f32
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn create_ragdoll_makes_eleven_bones_undoes_saves_and_falls_in_play() {
    let (_project, assets) = project("ragdoll3d");
    let (editor, mut client) = launch(&assets);
    wait_for(&mut client, "Floor");
    call(
        &mut client,
        Command::ViewCamera3D {
            position: Some([0.0, 1.2, 3.0]),
            target: Some([0.0, 0.8, 0.0]),
            projection: None,
        },
    );
    let placed = call(
        &mut client,
        Command::Instantiate {
            path: "models/character.gltf".to_owned(),
            at: Some(DragPoint::D3([0.0, 0.0, 0.0])),
            parent: None,
        },
    );
    let model = placed["root"].as_str().expect("its root").to_owned();
    assert!(ragdoll_of(&mut client, &model).is_none());

    // 1. Created: eleven bones, two boxes, a sphere and eight capsules.
    let made = call(
        &mut client,
        Command::RagdollCreate {
            entity: model.clone(),
        },
    );
    assert_eq!(made["bones"], 11, "{made}");
    let ragdoll = ragdoll_of(&mut client, &model).expect("a ragdoll");
    assert_eq!(shapes(&ragdoll), (2, 1, 8), "{ragdoll}");
    assert!(ragdoll.contains("active:false"), "{ragdoll}");
    assert_eq!(status(&mut client)["undo"], "AI: create ragdoll");

    // 2. One undo removes every bone; a redo brings them back.
    call(&mut client, Command::Undo);
    assert!(ragdoll_of(&mut client, &model).is_none());
    call(&mut client, Command::Redo);
    assert_eq!(ragdoll_of(&mut client, &model).as_deref(), Some(&*ragdoll));

    // 3. Saved and opened again: the same eleven bones.
    call(&mut client, Command::Save { path: None });
    call(
        &mut client,
        Command::Open {
            path: "scenes/box.ron".to_owned(),
            discard_changes: true,
        },
    );
    wait_for(&mut client, "Floor");
    assert_eq!(ragdoll_of(&mut client, &model).as_deref(), Some(&*ragdoll));
    let standing = pose(&mut client);

    // 4. In play, switched on by the bridge: the character falls, and the
    //    picture moves with it. Played, not stepped: a paused step runs
    //    the physics alone, and a ragdoll's turn is play's.
    call(&mut client, Command::Play);
    let playing = status_until(&mut client, |s| s["play"] == "Playing");
    assert_eq!(playing["play"], "Playing", "{playing}");
    // The scene view, from where the camera was put: the scene has no
    // camera of its own for the game view to show.
    call(&mut client, Command::GameView { show: Some(false) });
    std::thread::sleep(Duration::from_millis(500));
    let before = screenshot(&mut client);
    let on = ragdoll.replace("active:false", "active:true");
    let set = call(
        &mut client,
        Command::ComponentSet {
            entity: model.clone(),
            component: Ragdoll3D::NAME.to_owned(),
            ron: on,
        },
    );
    assert_eq!(set["playing"], true, "{set}");
    // Down: the hips under half their standing height.
    let start = Instant::now();
    let mut lowest = f32::MAX;
    while start.elapsed() < WAIT && lowest > 0.45 {
        lowest = lowest.min(hips_height(&mut client));
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(500));
    let after = screenshot(&mut client);
    let share = differing(&before, &after);
    assert!(lowest < 0.45, "the hips fell: {lowest} m\n{}", editor.log());
    assert!(
        share > 0.02,
        "the fallen character changes {:.1} % of the picture\n{}",
        share * 100.0,
        editor.log()
    );

    // 5. Stopped: the standing pose, and the ragdoll off, as authored.
    call(&mut client, Command::Stop);
    let stopped = status_until(&mut client, |s| s["play"] == "Editing");
    assert_eq!(stopped["play"], "Editing", "{stopped}");
    assert_eq!(pose(&mut client), standing);
    assert_eq!(ragdoll_of(&mut client, &model).as_deref(), Some(&*ragdoll));
    // The section came and went (create, undo, redo) without the widgets
    // after it changing ids between egui's passes.
    let log = editor.log();
    assert!(!log.contains("changed id between passes"), "{log}");
}
