//! A prefab saved turned and scaled, opened in context while playing: the
//! scene drawn around it only moved, never turned or scaled again, play
//! stopped first so the instance stands where it was edited, not where it
//! fell; a prefab opened in isolation over it, and Back to it in context.

use super::*;

/// The post's colour, linear.
const POST: [f32; 3] = [0.2, 0.3, 0.9];

/// Where the post's instance is placed.
const AT: [f64; 3] = [2.0, 0.5, 1.0];

/// A post: a box turned a quarter about Y and scaled (2, 1, ½), so its long
/// side runs along Z where it stands; a body that falls in play; a camera
/// with no tone curve under it.
fn post() -> String {
    let [r, g, b] = POST;
    format!(
        r#"(version: 2, entities: [
(id: "019fe500-0000-7000-8000-000000001840", components: {{"Name": "Post", "Transform3D": (translation:(0.0,0.0,0.0),rotation:(0.0,0.70710677,0.0,0.70710677),scale:(2.0,1.0,0.5)), "MeshInstance3D": (mesh:"builtin:cube",color:({r},{g},{b},1.0),{UNLIT}), "RigidBody3D": (body_type:Dynamic), "Collider3D": (shape:Box(half_extents:(0.5,0.5,0.5)))}}),
(id: "019fe500-0000-7000-8000-000000001841", components: {{"Name": "Eye", "Parent": "019fe500-0000-7000-8000-000000001840", "Transform3D": (translation:(0.0,1.0,5.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), {NO_CURVE}}}),
])"#
    )
}

/// Where the pixels drawn in `colour` are, seen as the view's camera sees
/// them: their middle, from the view's centre, and how wide and tall they
/// stand, all in heights of the picture — which a view's vertical field
/// of view fixes, whatever its width or height in pixels. `None` when none
/// are.
fn seen(picture: &image::RgbaImage, colour: [u8; 3]) -> Option<[f32; 4]> {
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let mut bounds: Option<[u32; 4]> = None;
    for (x, y, pixel) in picture.enumerate_pixels() {
        if near(pixel, colour, 3) {
            let b = bounds.get_or_insert([x, x, y, y]);
            *b = [b[0].min(x), b[1].max(x), b[2].min(y), b[3].max(y)];
        }
    }
    let [left, right, top, bottom] = bounds?.map(|n| n as f32);
    Some([
        ((left + right + 1.0) / 2.0 - w / 2.0) / h,
        ((top + bottom + 1.0) / 2.0 - h / 2.0) / h,
        (right - left + 1.0) / h,
        (bottom - top + 1.0) / h,
    ])
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn a_turned_prefab_opened_in_context_while_playing_and_one_nested_in_isolation() {
    let (_project, assets) = project();
    std::fs::write(assets.join("prefabs/post.prefab.ron"), post()).expect("the post");
    let (editor, mut client) = launch_on(&assets, Some("scenes/yard.ron"));
    wait_for(&mut client, "Wall");
    let placed = call(
        &mut client,
        Command::Instantiate {
            path: "prefabs/post.prefab.ron".to_owned(),
            at: Some([AT[0] as f32, AT[1] as f32, AT[2] as f32].into()),
            parent: None,
        },
    );
    let instance = placed["root"].as_str().expect("a root").to_owned();
    let placed_at = transform_at(&mut client, "Post");
    assert!(
        placed_at.contains("translation:(2.0,0.5,1.0)")
            && placed_at.contains("rotation:(0.0,0.70710677,0.0,0.70710677)")
            && placed_at.contains("scale:(2.0,1.0,0.5)"),
        "placed by a move alone, its root's turn and scale kept: {placed_at}"
    );
    call(
        &mut client,
        Command::ViewCamera3D {
            position: Some([0.0, 3.0, 9.0]),
            target: Some([0.0, 0.5, 0.0]),
            projection: None,
        },
    );
    // Nothing selected, so no outline eats into it.
    call(&mut client, Command::Select { entities: vec![] });
    let before = status(&mut client);
    let side_worlds = before["side_worlds"].as_u64().expect("a count");

    // The scene's view of the post, before play moves it.
    let colour = encode(POST);
    let shot = shot_until(&mut client, |s| centre_of(s, colour).1 > 200);
    let (_, scene_pixels) = centre_of(&shot, colour);
    assert!(
        scene_pixels > 200,
        "the post drawn: {scene_pixels}\n{}",
        editor.log()
    );
    let scene = seen(&shot, colour).expect("the post seen");

    // In play the post falls; opened in context then, play stops first
    // and the scene around it stands where the post was placed.
    call(&mut client, Command::Play);
    let start = Instant::now();
    while transform_at(&mut client, "Post").contains("translation:(2.0,0.5,1.0)") {
        assert!(
            start.elapsed() < WAIT,
            "the post never fell: {}\n{}",
            transform_at(&mut client, "Post"),
            editor.log()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let opened = call(
        &mut client,
        Command::PrefabOpenInContext {
            entity: instance.clone(),
        },
    );
    assert_eq!(opened["in_context"], true, "{opened}");
    let now = status(&mut client);
    assert_eq!(now["play"], "Editing", "{now}");
    assert_eq!(now["side_worlds"], side_worlds + 1, "{now}");

    // The instance is the prefab's root moved: the scene only moves back,
    // so the camera does, unturned.
    let carried = view_camera(&mut client);
    let expected = [
        [0.0 - AT[0], 3.0 - AT[1], 9.0 - AT[2]],
        [0.0 - AT[0], 0.5 - AT[1], 0.0 - AT[2]],
    ];
    assert!(
        within(carried[0], expected[0], 1e-4) && within(carried[1], expected[1], 1e-4),
        "{carried:?} against {expected:?}"
    );
    // The post drawn as the scene drew it: in the same place, as wide and
    // as tall — turned and scaled once, not twice, which would stand it a
    // unit cube. Within half a hundredth of the view's height (0.0015
    // when measured).
    let shot = shot_until(&mut client, |s| centre_of(s, colour).1 > 200);
    let in_context = seen(&shot, colour).expect("the post seen");
    for (what, (now, was)) in ["across", "down", "wide", "tall"]
        .iter()
        .zip(in_context.iter().zip(scene))
    {
        assert!(
            (now - was).abs() < 0.005,
            "{what}: {in_context:?} against {scene:?}\n{}",
            editor.log()
        );
    }

    // The pillar opened over it in isolation: nothing drawn around it, the
    // post's scene kept for Back.
    call(
        &mut client,
        Command::PrefabOpen {
            path: Some("prefabs/pillar.prefab.ron".to_owned()),
            entity: None,
        },
    );
    let nested = status(&mut client);
    assert_eq!(nested["prefab_context"], Value::Null, "{nested}");
    assert_eq!(nested["side_worlds"], side_worlds + 1, "{nested}");
    call(
        &mut client,
        Command::PrefabClose {
            discard_changes: false,
        },
    );
    let post_again = status(&mut client);
    assert_eq!(post_again["prefab_context"], true, "{post_again}");
    assert_eq!(post_again["side_worlds"], side_worlds + 1, "{post_again}");
    let returned = view_camera(&mut client);
    assert!(
        within(returned[0], carried[0], 1e-4) && within(returned[1], carried[1], 1e-4),
        "{returned:?} against {carried:?}"
    );

    // Back to the yard: the scene around the post dropped.
    call(
        &mut client,
        Command::PrefabClose {
            discard_changes: false,
        },
    );
    let back = status(&mut client);
    assert_eq!(back["prefab_context"], Value::Null, "{back}");
    assert_eq!(back["side_worlds"], side_worlds, "{back}");
}
