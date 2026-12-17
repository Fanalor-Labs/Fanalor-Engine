//! 3D prefab editing driven through the bridge (stage 182): a prefab
//! opened in context — the scene drawn around it at half strength where
//! its instance stood, never picked, never saved into it, toggled off and
//! on, and left as it was by Back, the 3D camera with it; then a variant
//! of the courtyard's `crate.glb` given a collider, following a re-export,
//! and an override of a `Transform3D` applied to it and reverted — the
//! glTF's bytes never written. And a prefab saved turned and scaled,
//! opened in context while playing, with one opened over it in isolation
//! (`prefab_mode3d/turned.rs`).
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored by
//! default. Under Xvfb with a software Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test prefab_mode3d -- --ignored

mod common;
#[path = "prefab_mode3d/turned.rs"]
mod turned;

use std::path::Path;
use std::time::{Duration, Instant};

use base64::Engine;
use common::{call, launch_on, project_with, wait_for, WAIT};
use fanalor_bridge::{BridgeClient, Command};
use serde_json::Value;

const UNLIT: &str = r#"material:Some(Path("materials/unlit.material.ron"))"#;
const NO_CURVE: &str = r#""Camera3D": (projection:Perspective(fov_y_degrees:50.0,near:0.1),priority:0,active:true,tonemap:r#None)"#;

/// The wall's colour, linear: unlit, through no tone curve, so drawn as
/// it is.
const WALL: [f32; 3] = [0.8, 0.6, 0.4];
/// The pillar prefab's colour, linear.
const PILLAR: [f32; 3] = [0.1, 0.7, 0.2];
const WALL_ID: &str = "019fe500-0000-7000-8000-000000001821";

/// A yard: a camera drawing with no tone curve, so the view's colours are
/// the surfaces' own, and an unlit wall two metres left of the origin.
fn yard() -> String {
    let [r, g, b] = WALL;
    format!(
        r#"(version: 2, entities: [
(id: "019fe500-0000-7000-8000-000000001820", components: {{"Name": "Eye", "Transform3D": (translation:(0.0,2.0,8.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), {NO_CURVE}}}),
(id: "{WALL_ID}", components: {{"Name": "Wall", "Transform3D": (translation:(-2.0,0.5,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:({r},{g},{b},1.0),{UNLIT})}}),
])"#
    )
}

/// The pillar: an unlit cube, and a camera with no tone curve under it,
/// so it too is seen as it is in its own mode.
fn pillar() -> String {
    let [r, g, b] = PILLAR;
    format!(
        r#"(version: 2, entities: [
(id: "019fe500-0000-7000-8000-000000001830", components: {{"Name": "Pillar", "Transform3D": (translation:(0.0,0.0,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:({r},{g},{b},1.0),{UNLIT})}}),
(id: "019fe500-0000-7000-8000-000000001831", components: {{"Name": "Eye", "Parent": "019fe500-0000-7000-8000-000000001830", "Transform3D": (translation:(0.0,1.0,5.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), {NO_CURVE}}}),
])"#
    )
}

fn decode(answer: &Value) -> image::RgbaImage {
    let png = base64::engine::general_purpose::STANDARD
        .decode(answer["png_base64"].as_str().expect("a png"))
        .expect("base64");
    image::load_from_memory(&png).expect("a png").to_rgba8()
}

fn screenshot(client: &mut BridgeClient) -> image::RgbaImage {
    decode(&call(client, Command::Screenshot))
}

/// A linear colour as the 8-bit sRGB the view writes.
fn encode(linear: [f32; 3]) -> [u8; 3] {
    linear.map(|c| {
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round().clamp(0.0, 255.0) as u8
    })
}

fn near(pixel: &image::Rgba<u8>, colour: [u8; 3], within: i32) -> bool {
    (0..3).all(|c| (i32::from(pixel[c]) - i32::from(colour[c])).abs() <= within)
}

/// The middle of the pixels drawn in `colour`, as a share of the picture,
/// and how many there are.
fn centre_of(picture: &image::RgbaImage, colour: [u8; 3]) -> ([f32; 2], usize) {
    let (mut x, mut y, mut n) = (0.0, 0.0, 0usize);
    for (px, py, pixel) in picture.enumerate_pixels() {
        if near(pixel, colour, 3) {
            x += px as f32 + 0.5;
            y += py as f32 + 0.5;
            n += 1;
        }
    }
    let n_f = n.max(1) as f32;
    (
        [
            x / n_f / picture.width() as f32,
            y / n_f / picture.height() as f32,
        ],
        n,
    )
}

fn pixel_at(picture: &image::RgbaImage, share: [f32; 2]) -> image::Rgba<u8> {
    let x = (share[0] * picture.width() as f32) as u32;
    let y = (share[1] * picture.height() as f32) as u32;
    *picture.get_pixel(x.min(picture.width() - 1), y.min(picture.height() - 1))
}

/// Screenshots until `ready` holds for the one taken, or `WAIT` passes:
/// the last one either way.
fn shot_until(
    client: &mut BridgeClient,
    ready: impl Fn(&image::RgbaImage) -> bool,
) -> image::RgbaImage {
    let start = Instant::now();
    loop {
        let shot = screenshot(client);
        if ready(&shot) || start.elapsed() > WAIT {
            return shot;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The 3D view's camera: its eye and what it looks at.
fn view_camera(client: &mut BridgeClient) -> [[f64; 3]; 2] {
    let answer = call(
        client,
        Command::ViewCamera3D {
            position: None,
            target: None,
            projection: None,
        },
    );
    let three = |key: &str| -> [f64; 3] {
        let v: Vec<f64> = answer[key]
            .as_array()
            .unwrap_or_else(|| panic!("{key}: {answer}"))
            .iter()
            .map(|n| n.as_f64().expect("a number"))
            .collect();
        [v[0], v[1], v[2]]
    };
    [three("position"), three("target")]
}

fn within(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tolerance)
}

fn status(client: &mut BridgeClient) -> Value {
    call(client, Command::Status)
}

fn selection(client: &mut BridgeClient) -> Vec<String> {
    status(client)["selection"]
        .as_array()
        .expect("a selection")
        .iter()
        .map(|id| id.as_str().expect("an id").to_owned())
        .collect()
}

/// Asks for a click at `at` and waits for the selection to change from
/// `before`, or `WAIT` to pass: the selection after.
fn click(client: &mut BridgeClient, at: [f32; 2], before: &[String]) -> Vec<String> {
    call(client, Command::ViewClick3D { at });
    let start = Instant::now();
    loop {
        let now = selection(client);
        if now != before || start.elapsed() > WAIT {
            return now;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Every entity the open document holds, as `read` answers.
fn entities(client: &mut BridgeClient) -> Vec<Value> {
    call(client, Command::Read)["entities"]
        .as_array()
        .expect("entities")
        .clone()
}

fn named<'a>(entities: &'a [Value], name: &str) -> &'a Value {
    entities
        .iter()
        .find(|e| e["name"] == name)
        .unwrap_or_else(|| panic!("{name} in {entities:?}"))
}

/// How many of the entities at and under `root` carry `component`.
fn count_under(entities: &[Value], root: &str, component: &str) -> usize {
    let mut under = vec![root.to_owned()];
    let mut grew = true;
    while grew {
        grew = false;
        for e in entities {
            let id = e["id"].as_str().expect("an id").to_owned();
            if !under.contains(&id)
                && e["parent"]
                    .as_str()
                    .is_some_and(|p| under.contains(&p.to_owned()))
            {
                under.push(id);
                grew = true;
            }
        }
    }
    entities
        .iter()
        .filter(|e| under.iter().any(|id| e["id"] == id.as_str()))
        .filter(|e| e["components"].get(component).is_some())
        .count()
}

/// The `Transform3D` of the entity at `path`, as RON.
fn transform_at(client: &mut BridgeClient, path: &str) -> String {
    let name = path.rsplit('/').next().expect("a name");
    let parent = path.rsplit_once('/').map(|(p, _)| p);
    let read = entities(client);
    let parent_id = parent.map(|p| resolve(&read, p));
    read.iter()
        .find(|e| {
            e["name"] == name
                && match &parent_id {
                    Some(id) => e["parent"] == id.as_str(),
                    None => e["parent"].is_null(),
                }
        })
        .and_then(|e| e["components"]["Transform3D"].as_str())
        .unwrap_or_else(|| panic!("a Transform3D at {path}"))
        .to_owned()
}

/// The id of the entity at the path of names `path`.
fn resolve(read: &[Value], path: &str) -> String {
    let mut parent: Option<String> = None;
    for name in path.split('/') {
        let found = read
            .iter()
            .find(|e| {
                e["name"] == name
                    && match &parent {
                        Some(id) => e["parent"] == id.as_str(),
                        None => e["parent"].is_null(),
                    }
            })
            .unwrap_or_else(|| panic!("{name} of {path}"));
        parent = Some(found["id"].as_str().expect("an id").to_owned());
    }
    parent.expect("a path of one name or more")
}

fn set_transform(client: &mut BridgeClient, entity: &str, y: f32) {
    call(
        client,
        Command::ComponentSet {
            entity: entity.to_owned(),
            component: "Transform3D".to_owned(),
            ron: format!(
                "(translation:(0.0,{y:?},0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0))"
            ),
        },
    );
}

/// `glb` with its first node moved to `at`: the JSON chunk rewritten and
/// padded to four bytes, the binary chunk as it was — a re-export.
fn moved_glb(bytes: &[u8], at: [f32; 3]) -> Vec<u8> {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    let json_len = word(12) as usize;
    let mut json: Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("the JSON chunk");
    json["nodes"][0]["translation"] = serde_json::json!(at);
    let mut text = serde_json::to_vec(&json).expect("written");
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let rest = &bytes[20 + json_len..];
    let mut out = Vec::new();
    out.extend_from_slice(&bytes[0..8]);
    out.extend_from_slice(&((20 + text.len() + rest.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(&bytes[16..20]);
    out.extend_from_slice(&text);
    out.extend_from_slice(rest);
    out
}

/// A project of the yard, the pillar prefab, the unlit material and the
/// courtyard's crate.
fn project() -> (fanalor_testkit::Scratch, std::path::PathBuf) {
    let (dir, assets) = project_with("prefab-mode3d", &yard());
    std::fs::rename(
        assets.join("scenes/box.ron"),
        assets.join("scenes/yard.ron"),
    )
    .expect("the yard");
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (from, to) in [
        (
            "assets/materials/unlit.material.ron",
            "materials/unlit.material.ron",
        ),
        (
            "games/courtyard/assets/models/crate.glb",
            "models/crate.glb",
        ),
    ] {
        let to = assets.join(to);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("folders");
        std::fs::copy(engine.join(from), to).expect("copied");
    }
    std::fs::create_dir_all(assets.join("prefabs")).expect("prefabs");
    std::fs::write(assets.join("prefabs/pillar.prefab.ron"), pillar()).expect("the pillar");
    (dir, assets)
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn a_prefab_in_context_and_a_model_s_variant_through_the_bridge() {
    let (_project, assets) = project();
    let (editor, mut client) = launch_on(&assets, Some("scenes/yard.ron"));
    wait_for(&mut client, "Wall");
    let placed = call(
        &mut client,
        Command::Instantiate {
            path: "prefabs/pillar.prefab.ron".to_owned(),
            at: Some([1.5, 0.5, 0.0].into()),
            parent: None,
        },
    );
    let instance = placed["root"].as_str().expect("a root").to_owned();
    call(
        &mut client,
        Command::Rename {
            entity: "Wall".to_owned(),
            name: "Brick wall".to_owned(),
        },
    );
    let parked = [[0.0, 3.0, 9.0], [0.0, 0.5, 0.0]];
    call(
        &mut client,
        Command::ViewCamera3D {
            position: Some([0.0, 3.0, 9.0]),
            target: Some([0.0, 0.5, 0.0]),
            projection: None,
        },
    );
    let before = status(&mut client);
    assert_eq!(before["unsaved_changes"], true, "{before}");
    let wall_before = named(&entities(&mut client), "Brick wall")["components"].clone();

    // The scene's view: the wall in its own colour, the pillar in its.
    let wall_colour = encode(WALL);
    let shot = shot_until(&mut client, |s| centre_of(s, wall_colour).1 > 200);
    let (wall_at, wall_pixels) = centre_of(&shot, wall_colour);
    assert!(
        wall_pixels > 200,
        "the wall drawn: {wall_pixels}\n{}",
        editor.log()
    );
    let (pillar_scene_at, pillar_scene_pixels) = centre_of(&shot, encode(PILLAR));
    assert!(
        pillar_scene_pixels > 200,
        "the pillar drawn in the scene: {pillar_scene_pixels}"
    );
    let side_worlds = before["side_worlds"].as_u64().expect("a count");

    // In context: the pillar's prefab, the yard around it at half strength.
    let opened = call(
        &mut client,
        Command::PrefabOpenInContext {
            entity: instance.clone(),
        },
    );
    assert_eq!(opened["in_context"], true, "{opened}");
    assert_eq!(
        opened["entities"], 2,
        "the prefab alone in the world: {opened}"
    );
    let now = status(&mut client);
    assert_eq!(now["prefab_context"], true, "{now}");
    assert_eq!(now["side_worlds"], side_worlds + 1, "{now}");
    assert_eq!(now["view"], "3D");
    // The view's camera carried into the prefab's frame: the instance's
    // place, (1.5, 0.5, 0), is the origin, so the yard is seen as it was.
    let carried = view_camera(&mut client);
    assert!(
        within(carried[0], [-1.5, 2.5, 9.0], 1e-4) && within(carried[1], [-1.5, 0.0, 0.0], 1e-4),
        "{carried:?}"
    );

    let half = encode(WALL.map(|c| c * 0.5));
    let shot = shot_until(&mut client, |s| near(&pixel_at(s, wall_at), half, 4));
    let wall_pixel = pixel_at(&shot, wall_at);
    assert!(
        near(&wall_pixel, half, 4),
        "the wall at half its colour: {wall_pixel:?}, not {half:?}\n{}",
        editor.log()
    );
    // The prefab, at the origin, drawn where its instance stood: within a
    // hundredth of the view, the prefab bar's row having made the view a
    // little shorter, so wider for its height (0.6228 against 0.6293 when
    // measured).
    let (pillar_at, pillar_pixels) = centre_of(&shot, encode(PILLAR));
    assert!(pillar_pixels > 200, "the pillar drawn: {pillar_pixels}");
    assert!(
        (pillar_at[0] - pillar_scene_at[0]).abs() < 0.01
            && (pillar_at[1] - pillar_scene_at[1]).abs() < 0.01,
        "where its instance was: {pillar_at:?} against {pillar_scene_at:?}"
    );

    // A click on the wall selects nothing; one on the pillar, the pillar.
    let pillar = resolve(&entities(&mut client), "Pillar");
    call(
        &mut client,
        Command::Select {
            entities: vec![pillar.clone()],
        },
    );
    let after = click(&mut client, wall_at, std::slice::from_ref(&pillar));
    assert!(after.is_empty(), "a click on the scene selected {after:?}");
    let after = click(&mut client, pillar_at, &[]);
    assert_eq!(after, [pillar], "a click on the prefab selects it");

    // Toggled back to isolation, the wall is gone; in again, back at half.
    call(&mut client, Command::PrefabContext { shown: false });
    assert_eq!(status(&mut client)["prefab_context"], false);
    let shot = shot_until(&mut client, |s| !near(&pixel_at(s, wall_at), half, 12));
    assert!(!near(&pixel_at(&shot, wall_at), half, 12), "isolation");
    call(&mut client, Command::PrefabContext { shown: true });
    let shot = shot_until(&mut client, |s| near(&pixel_at(s, wall_at), half, 4));
    assert!(near(&pixel_at(&shot, wall_at), half, 4), "in context again");

    // An edit saved writes the prefab's two records and none of the yard's.
    set_transform(&mut client, "Pillar/Eye", 1.5);
    call(&mut client, Command::Save { path: None });
    let saved = std::fs::read_to_string(assets.join("prefabs/pillar.prefab.ron")).expect("saved");
    assert_eq!(saved.matches("id: \"").count(), 2, "{saved}");
    assert!(
        !saved.contains(WALL_ID) && !saved.contains("Brick wall"),
        "{saved}"
    );

    // Back: the yard, its history and its `*` as they were, the camera
    // where it was parked.
    call(
        &mut client,
        Command::PrefabClose {
            discard_changes: false,
        },
    );
    let back = status(&mut client);
    assert_eq!(back["prefab_context"], Value::Null, "{back}");
    for key in [
        "unsaved_changes",
        "undo",
        "redo",
        "entities",
        "scene",
        "side_worlds",
    ] {
        assert_eq!(back[key], before[key], "{key}: {back} against {before}");
    }
    assert_eq!(
        named(&entities(&mut client), "Brick wall")["components"],
        wall_before
    );
    let returned = view_camera(&mut client);
    assert!(
        within(returned[0], parked[0], 1e-4) && within(returned[1], parked[1], 1e-4),
        "{returned:?} against {parked:?}"
    );

    // A variant of the crate model, given a collider in its own mode: the
    // instance placed before it takes exactly one more, the glTF unwritten.
    let glb = std::fs::read(assets.join("models/crate.glb")).expect("the crate");
    let made = call(
        &mut client,
        Command::PrefabVariant {
            path: "models/crate.glb".to_owned(),
        },
    );
    let variant = made["variant"].as_str().expect("a path").to_owned();
    assert_eq!(variant, "models/crate Variant.prefab.ron");
    let a = call(
        &mut client,
        Command::Instantiate {
            path: variant.clone(),
            at: Some([0.0, 0.0, 3.0].into()),
            parent: None,
        },
    )["root"]
        .as_str()
        .expect("a root")
        .to_owned();
    call(
        &mut client,
        Command::Rename {
            entity: a.clone(),
            name: "A".to_owned(),
        },
    );
    assert_eq!(count_under(&entities(&mut client), &a, "Collider3D"), 0);
    let camera_before = view_camera(&mut client);
    call(
        &mut client,
        Command::PrefabOpen {
            path: Some(variant.clone()),
            entity: None,
        },
    );
    assert_eq!(status(&mut client)["prefab_context"], Value::Null);
    call(
        &mut client,
        Command::ComponentSet {
            entity: "crate".to_owned(),
            component: "Collider3D".to_owned(),
            ron: "(shape:Box(half_extents:(0.5,0.5,0.5)))".to_owned(),
        },
    );
    call(&mut client, Command::Save { path: None });
    call(
        &mut client,
        Command::PrefabClose {
            discard_changes: false,
        },
    );
    let returned = view_camera(&mut client);
    assert!(
        within(returned[0], camera_before[0], 1e-4) && within(returned[1], camera_before[1], 1e-4),
        "{returned:?} against {camera_before:?}"
    );
    assert_eq!(count_under(&entities(&mut client), &a, "Collider3D"), 1);
    assert_eq!(
        std::fs::read(assets.join("models/crate.glb")).expect("the crate"),
        glb
    );

    // Re-exported with its box a metre up: the instance follows, the
    // collider kept.
    let moved = moved_glb(&glb, [0.0, 1.0, 0.0]);
    std::fs::write(assets.join("models/crate.glb"), &moved).expect("re-exported");
    let start = Instant::now();
    while !transform_at(&mut client, "A/Import/Box").contains("translation:(0.0,1.0,0.0)") {
        assert!(
            start.elapsed() < WAIT,
            "the re-export never reached the instance: {}\n{}",
            transform_at(&mut client, "A/Import/Box"),
            editor.log()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(count_under(&entities(&mut client), &a, "Collider3D"), 1);

    // Apply from A with its box moved writes the variant; B follows; the
    // glTF is as exported.
    let b = call(
        &mut client,
        Command::Instantiate {
            path: variant.clone(),
            at: Some([3.0, 0.0, 3.0].into()),
            parent: None,
        },
    )["root"]
        .as_str()
        .expect("a root")
        .to_owned();
    call(
        &mut client,
        Command::Rename {
            entity: b,
            name: "B".to_owned(),
        },
    );
    let variant_before = std::fs::read(assets.join(&variant)).expect("the variant");
    set_transform(&mut client, "A/Import/Box", 0.25);
    let applied = call(
        &mut client,
        Command::PrefabApply {
            entity: "A".to_owned(),
        },
    );
    assert_eq!(applied["applied"], variant.as_str(), "{applied}");
    assert_ne!(
        std::fs::read(assets.join(&variant)).expect("the variant"),
        variant_before
    );
    assert!(
        transform_at(&mut client, "B/Import/Box").contains("translation:(0.0,0.25,0.0)"),
        "{}",
        transform_at(&mut client, "B/Import/Box")
    );
    assert_eq!(
        std::fs::read(assets.join("models/crate.glb")).expect("the crate"),
        moved
    );
    // The model's own instance takes no Apply: the glTF is its exporter's.
    let plain = call(
        &mut client,
        Command::Instantiate {
            path: "models/crate.glb".to_owned(),
            at: Some([-3.0, 0.0, 3.0].into()),
            parent: None,
        },
    )["root"]
        .as_str()
        .expect("a root")
        .to_owned();
    let refused = client.call(Command::PrefabApply { entity: plain }, WAIT);
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(
        std::fs::read(assets.join("models/crate.glb")).expect("the crate"),
        moved
    );

    // B's box moved is a Transform3D override; reverted, it is the
    // variant's again.
    set_transform(&mut client, "B/Import/Box", 2.0);
    let reverted = call(
        &mut client,
        Command::PrefabRevert {
            entity: "B/Import/Box".to_owned(),
            component: Some("Transform3D".to_owned()),
        },
    );
    assert_eq!(reverted["overrides"], serde_json::json!([]), "{reverted}");
    assert!(
        transform_at(&mut client, "B/Import/Box").contains("translation:(0.0,0.25,0.0)"),
        "{}",
        transform_at(&mut client, "B/Import/Box")
    );
}
