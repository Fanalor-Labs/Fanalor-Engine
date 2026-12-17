//! 3D snapping to what is drawn (stage 180) driven through the bridge's
//! `snap_3d`, as End, a Ctrl+Shift drag of the move gizmo's centre and a
//! V drag do it: a cube dropped onto the floor by its bottom, one undo
//! taking it back up; a cube over nothing left where it is with one
//! Console line saying so; a cube set on a wall, its up along the wall's
//! normal; one cube's corner onto another's; and the front orthographic
//! view's grid standing in the view's plane, many columns lit.
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored by
//! default. Under Xvfb with a software Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test snap3d -- --ignored

mod common;

use std::time::{Duration, Instant};

use base64::Engine;
use common::{call, launch, project_with, wait_for, WAIT};
use fanalor_bridge::{BridgeClient, Command};
use serde_json::Value;

/// A 20 m floor at y = 0; a 4 m wall at x = 3 facing −X (the plane's up
/// turned 90° about Z); a cube 5 m up over the floor; a cube 5 m up past
/// the floor's edge, over nothing; a cube on the floor to snap corners to.
const SCENE: &str = r#"(version: 2, entities: [
(id: "019fe500-0000-7000-8000-0000000001b0", components: {"Name": "Floor", "Transform3D": (translation:(0.0,0.0,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(20.0,1.0,20.0)), "MeshInstance3D": (mesh:"builtin:plane",color:(0.4,0.4,0.4,1.0))}),
(id: "019fe500-0000-7000-8000-0000000001b1", components: {"Name": "Wall", "Transform3D": (translation:(3.0,2.0,0.0),rotation:(0.0,0.0,0.70710677,0.70710677),scale:(4.0,1.0,4.0)), "MeshInstance3D": (mesh:"builtin:plane",color:(0.3,0.3,0.6,1.0))}),
(id: "019fe500-0000-7000-8000-0000000001b2", components: {"Name": "Cube", "Transform3D": (translation:(0.0,5.0,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:(0.9,0.1,0.1,1.0))}),
(id: "019fe500-0000-7000-8000-0000000001b3", components: {"Name": "Floating", "Transform3D": (translation:(30.0,5.0,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:(0.1,0.9,0.1,1.0))}),
(id: "019fe500-0000-7000-8000-0000000001b4", components: {"Name": "Corner", "Transform3D": (translation:(-3.0,0.5,-2.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:(0.1,0.1,0.9,1.0))})
])"#;

fn snap(
    client: &mut BridgeClient,
    mode: &str,
    entity: &str,
    from: Option<[f32; 3]>,
    to: Option<[f32; 3]>,
) -> Value {
    call(
        client,
        Command::Snap3D {
            mode: mode.to_owned(),
            entity: Some(entity.to_owned()),
            from,
            to,
        },
    )
}

/// `entity`'s translation as the scene holds it.
fn translation_of(client: &mut BridgeClient, entity: &str) -> [f64; 3] {
    let read = call(client, Command::Read);
    let ron = read["entities"]
        .as_array()
        .expect("entities")
        .iter()
        .find(|e| e["name"] == entity)
        .and_then(|e| e["components"]["Transform3D"].as_str())
        .unwrap_or_else(|| panic!("{entity} has a Transform3D: {read}"))
        .to_owned();
    let inside = ron
        .split("translation:(")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .unwrap_or_else(|| panic!("a translation: {ron}"));
    let numbers: Vec<f64> = inside
        .split(',')
        .map(|n| n.parse().expect("a number"))
        .collect();
    [numbers[0], numbers[1], numbers[2]]
}

fn numbers(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("an array: {value}"))
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

fn near(got: &[f64], want: [f64; 3], within: f64) -> bool {
    got.iter().zip(want).all(|(g, w)| (g - w).abs() <= within)
}

/// The Console's info lines holding `text`.
fn console(client: &mut BridgeClient, text: &str) -> Vec<Value> {
    let answer = call(
        client,
        Command::Console {
            level: Some("info".to_owned()),
            filter: Some(text.to_owned()),
            last: None,
        },
    );
    answer["lines"].as_array().cloned().unwrap_or_default()
}

/// The vertical grid lines across the middle of the picture: columns
/// where most rows of the middle band stand out from the pixels three
/// columns to each side. The sky behind changes down a column, not
/// across a row, so it cancels; a line standing in the view's plane does
/// not. Over the preview sky the grid is faint — a line is some 3 to 9
/// levels darker, summed over the channels — so any step counts.
fn lit_columns(picture: &image::RgbaImage) -> usize {
    let (width, height) = picture.dimensions();
    let luma = |x: u32, y: u32| {
        let p = picture.get_pixel(x, y);
        i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2])
    };
    let rows = (height * 2 / 5)..(height * 3 / 5);
    let band = rows.len().max(1);
    ((width * 3 / 10)..(width * 7 / 10))
        .filter(|&x| {
            let stands_out = rows
                .clone()
                .filter(|&y| {
                    let here = luma(x, y);
                    (here - luma(x - 3, y)).abs() > 2 && (here - luma(x + 3, y)).abs() > 2
                })
                .count();
            stands_out * 2 > band
        })
        .count()
}

fn screenshot(client: &mut BridgeClient) -> image::RgbaImage {
    let shot = call(client, Command::Screenshot);
    let png = base64::engine::general_purpose::STANDARD
        .decode(shot["png_base64"].as_str().expect("a png"))
        .expect("base64");
    image::load_from_memory(&png).expect("a png").to_rgba8()
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn floor_surface_and_vertex_snaps_and_the_front_view_s_grid_through_the_bridge() {
    let (_project, assets) = project_with("snap3d", SCENE);
    let (editor, mut client) = launch(&assets);
    wait_for(&mut client, "Cube");
    call(
        &mut client,
        Command::ViewCamera3D {
            position: Some([-4.0, 4.0, 8.0]),
            target: Some([0.0, 1.0, 0.0]),
            projection: Some("perspective".to_owned()),
        },
    );

    // Dropped: its bottom on the floor. The meshes are the 3D view's, so
    // the first snap waits for the view's first frame.
    let floor = Command::Snap3D {
        mode: "floor".to_owned(),
        entity: Some("Cube".to_owned()),
        from: None,
        to: None,
    };
    let start = Instant::now();
    let dropped = loop {
        match client.call(floor.clone(), WAIT) {
            Ok(answer) => break answer,
            Err(e) if start.elapsed() > WAIT => {
                panic!(
                    "the drop was refused: {e}; the editor logged:\n{}",
                    editor.log()
                )
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    assert_eq!(dropped["moved"], 1, "{dropped}");
    let landed = translation_of(&mut client, "Cube");
    assert!(near(&landed, [0.0, 0.5, 0.0], 1.0e-4), "{landed:?}");
    // One undo entry, named as the bridge's edits are: one undo puts it
    // back up.
    let status = call(&mut client, Command::Status);
    assert_eq!(status["undo"], "AI: snap", "{status}");
    call(&mut client, Command::Undo);
    let back = translation_of(&mut client, "Cube");
    assert!(near(&back, [0.0, 5.0, 0.0], 1.0e-4), "{back:?}");

    // A snap it does not know is refused before anything else is asked.
    let sideways = Command::Snap3D {
        mode: "sideways".to_owned(),
        entity: None,
        from: None,
        to: None,
    };
    let refused = client.call(sideways, WAIT).expect_err("no such snap");
    assert!(refused.contains("no 3D snap"), "{refused}");

    // Over nothing: it stays, and one Console line says so.
    let over_nothing = snap(&mut client, "floor", "Floating", None, None);
    assert_eq!(over_nothing["moved"], 0, "{over_nothing}");
    assert_eq!(over_nothing["nothing_below"], 1, "{over_nothing}");
    let stayed = translation_of(&mut client, "Floating");
    assert!(near(&stayed, [30.0, 5.0, 0.0], 1.0e-6), "{stayed:?}");
    let said = console(&mut client, "Snap to floor: nothing is drawn below");
    assert_eq!(said.len(), 1, "{said:?}");

    // Set on the wall, aligned: its bottom face on the wall's face at
    // x = 3, its up along the wall's normal, −X.
    call(
        &mut client,
        Command::Snap {
            enabled: None,
            step: None,
            angle: None,
            scale: None,
            align: Some(true),
        },
    );
    let on_wall = snap(&mut client, "surface", "Cube", None, Some([3.0, 1.5, 0.3]));
    let at = numbers(&on_wall["translation"]);
    assert!(near(&at, [2.5, 1.5, 0.3], 1.0e-3), "{on_wall}");
    let q = numbers(&on_wall["rotation"]);
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let up = [
        2.0 * (x * y - w * z),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + w * x),
    ];
    let lean = (-up[0]).clamp(-1.0, 1.0).acos();
    assert!(lean <= 1.0e-3, "its up {up:?} leans {lean} rad off −X");
    call(&mut client, Command::Undo);

    // V-dragged by its corner nearest the camera onto the other cube's:
    // the two corners meet.
    let held = [0.5, 4.5, 0.5];
    let onto = [-2.5, 1.0, -1.5];
    let met = snap(&mut client, "vertex", "Cube", Some(held), Some(onto));
    let at = numbers(&met["translation"]);
    let want = [
        f64::from(onto[0] - held[0]),
        5.0 + f64::from(onto[1] - held[1]),
        f64::from(onto[2] - held[2]),
    ];
    assert!(near(&at, want, 1.0e-5), "{met}: want {want:?}");

    // Looking down −Z orthographically, away from the scene: the grid
    // stands in the XY plane and fills the view with columns.
    call(
        &mut client,
        Command::ViewCamera3D {
            position: Some([0.0, 20.0, 10.0]),
            target: Some([0.0, 20.0, 0.0]),
            projection: Some("orthographic".to_owned()),
        },
    );
    let start = Instant::now();
    let columns = loop {
        let columns = lit_columns(&screenshot(&mut client));
        if columns > 10 || start.elapsed() > WAIT {
            break columns;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    assert!(
        columns > 10,
        "the front view's grid lights {columns} columns; the editor logged:\n{}",
        editor.log()
    );
}
