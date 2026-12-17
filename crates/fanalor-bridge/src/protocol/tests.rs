//! A request and a response through their wire form.

use super::*;

#[test]
fn a_command_reads_back_from_its_line() {
    let request = Request {
        id: 7,
        command: Command::ComponentSet {
            entity: "Player".into(),
            component: "Sprite2D".into(),
            ron: "(color: (1.0, 0.0, 0.0, 1.0))".into(),
        },
    };
    let line = serde_json::to_string(&request).expect("writes");
    assert!(line.contains("\"op\":\"component_set\""), "{line}");
    assert_eq!(
        serde_json::from_str::<Request>(&line).expect("reads"),
        request
    );
    let response = Response::answer(7, Err("no such entity".into()));
    let back: Response =
        serde_json::from_str(&serde_json::to_string(&response).expect("writes")).expect("reads");
    assert_eq!(back.into_result(), Err("no such entity".to_owned()));
}

#[test]
fn the_3d_view_s_camera_is_view_camera_3d_on_the_wire_and_every_field_optional() {
    let request = Request {
        id: 3,
        command: Command::ViewCamera3D {
            position: Some([1.0, 2.0, 3.0]),
            target: None,
            projection: Some("orthographic".into()),
        },
    };
    let line = serde_json::to_string(&request).expect("writes");
    assert!(line.contains("\"op\":\"view_camera_3d\""), "{line}");
    assert_eq!(
        serde_json::from_str::<Request>(&line).expect("reads"),
        request
    );
    let bare: Request =
        serde_json::from_str(r#"{"id":4,"command":{"op":"view_camera_3d"}}"#).expect("reads");
    assert_eq!(
        bare.command,
        Command::ViewCamera3D {
            position: None,
            target: None,
            projection: None,
        }
    );
}

#[test]
fn a_drag_takes_two_numbers_a_point_in_2d_and_three_in_3d() {
    let flat: Request = serde_json::from_str(
        r#"{"id":5,"command":{"op":"drag","entity":"Box","tool":"move","from":[0,0],"to":[0.5,1]}}"#,
    )
    .expect("a 2D drag reads as it always has");
    assert_eq!(
        flat.command,
        Command::Drag {
            entity: "Box".into(),
            tool: "move".into(),
            from: DragPoint::D2([0.0, 0.0]),
            to: DragPoint::D2([0.5, 1.0]),
            axis: None,
            space: None,
        }
    );
    let deep = Request {
        id: 6,
        command: Command::Drag {
            entity: "Cube".into(),
            tool: "rotate".into(),
            from: [1.0, 0.0, 0.0].into(),
            to: [0.0, 0.0, -1.0].into(),
            axis: Some("y".into()),
            space: Some("local".into()),
        },
    };
    let line = serde_json::to_string(&deep).expect("writes");
    assert!(line.contains("\"from\":[1.0,0.0,0.0]"), "{line}");
    assert_eq!(serde_json::from_str::<Request>(&line).expect("reads"), deep);
    assert!(serde_json::from_str::<Request>(
        r#"{"id":7,"command":{"op":"drag","entity":"Box","tool":"move","from":[0],"to":[1]}}"#
    )
    .is_err());
}

#[test]
fn the_camera_inset_is_camera_inset_on_the_wire() {
    let request: Request =
        serde_json::from_str(r#"{"id":5,"command":{"op":"camera_inset"}}"#).expect("reads");
    assert_eq!(request.command, Command::CameraInset);
}

#[test]
fn the_thumbnails_are_thumbnails_on_the_wire() {
    let request: Request =
        serde_json::from_str(r#"{"id":6,"command":{"op":"thumbnails"}}"#).expect("reads");
    assert_eq!(request.command, Command::Thumbnails);
}

#[test]
fn a_drag_point_of_another_length_is_refused_by_name() {
    let error = serde_json::from_str::<DragPoint>("[1, 2, 3, 4]").expect_err("four numbers");
    assert!(error.to_string().contains("not 4 numbers"), "{error}");
    assert_eq!(
        serde_json::from_str::<DragPoint>("[1, 2]").expect("two"),
        DragPoint::D2([1.0, 2.0])
    );
}

#[test]
fn an_instance_is_placed_by_a_point_of_either_dimension_or_where_its_file_put_it() {
    let placed: Request = serde_json::from_str(
        r#"{"id":8,"command":{"op":"instantiate","path":"models/crate.glb","at":[1,0,-2],"parent":"Props"}}"#,
    )
    .expect("reads");
    assert_eq!(
        placed.command,
        Command::Instantiate {
            path: "models/crate.glb".into(),
            at: Some(DragPoint::D3([1.0, 0.0, -2.0])),
            parent: Some("Props".into()),
        }
    );
    assert_eq!(placed.command.label(), "AI: instantiate");
    let bare: Request =
        serde_json::from_str(r#"{"id":9,"command":{"op":"instantiate","path":"coin.prefab.ron"}}"#)
            .expect("reads");
    assert_eq!(
        bare.command,
        Command::Instantiate {
            path: "coin.prefab.ron".into(),
            at: None,
            parent: None,
        }
    );
}

#[test]
fn the_game_view_is_game_view_on_the_wire_and_show_optional() {
    let bare: Request =
        serde_json::from_str(r#"{"id":9,"command":{"op":"game_view"}}"#).expect("reads");
    assert_eq!(bare.command, Command::GameView { show: None });
    let shown: Request =
        serde_json::from_str(r#"{"id":9,"command":{"op":"game_view","show":true}}"#)
            .expect("reads");
    assert_eq!(shown.command, Command::GameView { show: Some(true) });
}

#[test]
fn create_ragdoll_is_ragdoll_create_on_the_wire_and_its_own_undo_entry() {
    let request: Request =
        serde_json::from_str(r#"{"id":6,"command":{"op":"ragdoll_create","entity":"Character"}}"#)
            .expect("reads");
    assert_eq!(
        request.command,
        Command::RagdollCreate {
            entity: "Character".to_owned()
        }
    );
    assert_eq!(request.command.label(), "AI: create ragdoll");
}

#[test]
fn a_3d_snap_is_snap_3d_on_the_wire_and_snap_reads_without_align() {
    let request = Request {
        id: 8,
        command: Command::Snap3D {
            mode: "vertex".into(),
            entity: Some("Cube".into()),
            from: Some([0.5, 1.0, 0.5]),
            to: Some([2.5, 0.0, -0.5]),
        },
    };
    let line = serde_json::to_string(&request).expect("writes");
    assert!(line.contains("\"op\":\"snap_3d\""), "{line}");
    assert_eq!(
        serde_json::from_str::<Request>(&line).expect("reads"),
        request
    );
    let floor: Request =
        serde_json::from_str(r#"{"id":9,"command":{"op":"snap_3d","mode":"floor"}}"#)
            .expect("a floor snap of the selection reads");
    assert_eq!(
        floor.command,
        Command::Snap3D {
            mode: "floor".into(),
            entity: None,
            from: None,
            to: None,
        }
    );
    // A client from before `align` still reads.
    let snap: Request =
        serde_json::from_str(r#"{"id":10,"command":{"op":"snap","enabled":true}}"#).expect("reads");
    assert_eq!(
        snap.command,
        Command::Snap {
            enabled: Some(true),
            step: None,
            angle: None,
            scale: None,
            align: None,
        }
    );
}

#[test]
fn the_3d_prefab_commands_are_named_on_the_wire_as_their_tools_are() {
    let wire = [
        (
            r#"{"id":1,"command":{"op":"view_click_3d","at":[0.25,0.5]}}"#,
            Command::ViewClick3D { at: [0.25, 0.5] },
        ),
        (
            r#"{"id":1,"command":{"op":"prefab_open_in_context","entity":"Crate"}}"#,
            Command::PrefabOpenInContext {
                entity: "Crate".into(),
            },
        ),
        (
            r#"{"id":1,"command":{"op":"prefab_context","shown":false}}"#,
            Command::PrefabContext { shown: false },
        ),
        (
            r#"{"id":1,"command":{"op":"prefab_apply","entity":"Crate"}}"#,
            Command::PrefabApply {
                entity: "Crate".into(),
            },
        ),
        (
            r#"{"id":1,"command":{"op":"prefab_revert","entity":"Crate/Box"}}"#,
            Command::PrefabRevert {
                entity: "Crate/Box".into(),
                component: None,
            },
        ),
    ];
    for (line, command) in wire {
        let read: Request = serde_json::from_str(line).expect("reads");
        assert_eq!(read.command, command, "{line}");
        let written = serde_json::to_string(&read).expect("writes");
        assert_eq!(
            serde_json::from_str::<Request>(&written).expect("reads"),
            read
        );
    }
}
