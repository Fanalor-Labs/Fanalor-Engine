//! The skin section: shown without an edit, its joints added and removed
//! with their binds, its status read through the hierarchy.

use super::*;

fn shown(skin: &mut Skin3D) -> Option<&'static str> {
    let status = SkinStatus {
        root: None,
        found: vec![false; skin.joints.len()],
    };
    let ctx = egui::Context::default();
    let mut claim = None;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        claim = show(ui, skin, &status);
    });
    claim
}

#[test]
fn showing_a_skin_edits_nothing_however_deep_its_root() {
    let mut skin = Skin3D {
        root: 100,
        joints: vec!["Hip".into()],
        inverse_binds: Vec::new(),
    };
    let before = skin.clone();
    assert_eq!(shown(&mut skin), None, "no edit claimed");
    assert_eq!(skin, before);
}

const I: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn down() -> [f32; 16] {
    let mut m = I;
    m[13] = -1.0;
    m
}

fn skin(joints: &[&str], inverse_binds: Vec<[f32; 16]>) -> Skin3D {
    Skin3D {
        root: 1,
        joints: joints.iter().map(|j| (*j).to_owned()).collect(),
        inverse_binds,
    }
}

#[test]
fn a_joint_added_binds_at_the_identity_and_one_removed_takes_its_bind() {
    let mut leg = skin(&["Hip", "Hip/Knee"], vec![I, down()]);
    edit_joints(&mut leg, JointEdit::Add);
    assert_eq!(leg.joints, ["Hip", "Hip/Knee", ""]);
    assert_eq!(leg.inverse_binds, [I, down(), I]);
    edit_joints(&mut leg, JointEdit::Remove(0));
    assert_eq!(leg.joints, ["Hip/Knee", ""]);
    assert_eq!(leg.inverse_binds, [down(), I], "the knee keeps its bind");
    edit_joints(&mut leg, JointEdit::Remove(7));
    assert_eq!(leg.joints.len(), 2, "a row that is not there is no edit");
}

#[test]
fn binds_out_of_step_with_the_joints_are_brought_in_step_by_an_edit() {
    // Fewer binds than joints: the second joint bound at the identity,
    // so padding with it changes nothing drawn.
    let mut fewer = skin(&["A", "B"], vec![down()]);
    edit_joints(&mut fewer, JointEdit::Add);
    assert_eq!(fewer.inverse_binds, [down(), I, I]);
    let mut fewer = skin(&["A", "B"], vec![down()]);
    edit_joints(&mut fewer, JointEdit::Remove(1));
    assert_eq!((fewer.joints.len(), fewer.inverse_binds.len()), (1, 1));
    // More: a bind past the joints was unused.
    let mut more = skin(&["A"], vec![down(), down(), down()]);
    edit_joints(&mut more, JointEdit::Add);
    assert_eq!(more.inverse_binds, [down(), I]);
}

#[test]
fn the_status_finds_each_joint_under_the_root() {
    use fanalor_scene::{hierarchy, Name, SceneId};
    let mut world = World::new();
    let named = |world: &mut World, name: &str, parent: Option<Entity>| {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Name::new(name));
        if let Some(parent) = parent {
            hierarchy::set_parent(world, e, parent).expect("a plain reparent");
        }
        e
    };
    let rig = named(&mut world, "Rig", None);
    let hip = named(&mut world, "Hip", Some(rig));
    named(&mut world, "Knee", Some(hip));
    let leg = named(&mut world, "Leg", Some(rig));
    hierarchy::resolve_parents(&mut world);
    let mut leg_skin = skin(&["Hip", "Hip/Knee", "Lost"], Vec::new());
    let status = SkinStatus::of(&world, leg, &leg_skin);
    assert_eq!(status.root.as_deref(), Some("Rig"));
    assert_eq!(status.found, [true, true, false]);
    leg_skin.root = 3;
    let status = SkinStatus::of(&world, leg, &leg_skin);
    assert_eq!(status.root, None);
    assert_eq!(status.found, [false, false, false]);
}
