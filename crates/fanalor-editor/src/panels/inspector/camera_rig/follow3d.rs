//! The 3D follow section: what it orbits, how far, and what turns it.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{CameraFollow3D, FollowMode3D, LookActions};

use super::super::active;
use super::follow::pick_target;
use super::number;

const EDIT: &str = "Edit camera rig";

pub(super) fn follow(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    ui.label(RichText::new("Follow 3D").strong()).on_hover_text(
        "orbits a target on an arm that shortens at walls, or sits at its eyes, \
         while the game runs",
    );
    let current = world.get::<CameraFollow3D>(entity).and_then(|r| r.target);
    let mut claim = None;
    if let Some(picked) = pick_target(ui, world, entity, current, CameraFollow3D::NAME) {
        if let Some(rig) = world.get_mut::<CameraFollow3D>(entity) {
            rig.target = picked;
            rig.snap();
            claim = Some("Set follow target");
        }
    }
    let rig = world
        .get_mut::<CameraFollow3D>(entity)
        .expect("tested by the caller");
    egui::Grid::new("camera_follow_3d")
        .num_columns(2)
        .show(ui, |ui| {
            claim = claim.or(mode(ui, &mut rig.mode));
            claim = claim.or(vector(
                ui,
                "offset",
                &mut rig.offset,
                "the pivot it turns about, from the target's origin: shoulders or eyes",
            ));
            claim = claim.or(degrees(
                ui,
                "pitch",
                &mut rig.pitch_limits,
                "the lowest and highest it tilts; below zero looks down",
            ));
            ui.label("yaw limits")
                .on_hover_text("bounds on how far it turns; off turns all the way round");
            let mut bounded = rig.yaw_limits.is_some();
            if ui.checkbox(&mut bounded, "").changed() {
                rig.yaw_limits = bounded.then_some(Vec2::new(-1.0, 1.0));
                claim = claim.or(Some("Toggle yaw limits"));
            }
            ui.end_row();
            if let Some(limits) = rig.yaw_limits.as_mut() {
                claim = claim.or(degrees(ui, "yaw", limits, "the least and most yaw"));
            }
            claim = claim.or(number(
                ui,
                "smoothing",
                &mut rig.smoothing,
                "how fast it closes on the target and lets the arm out; 0 snaps",
            ));
            ui.label("look").on_hover_text(
                "turned by four actions of the input map, read once a frame; off, \
                 only the game turns it",
            );
            let mut looking = rig.look.is_some();
            if ui.checkbox(&mut looking, "").changed() {
                rig.look = looking.then(|| LookActions {
                    left: "look_left".into(),
                    right: "look_right".into(),
                    down: "look_down".into(),
                    up: "look_up".into(),
                });
                claim = claim.or(Some("Toggle follow look"));
            }
            ui.end_row();
            if let Some(look) = rig.look.as_mut() {
                for (label, action) in [
                    ("left", &mut look.left),
                    ("right", &mut look.right),
                    ("down", &mut look.down),
                    ("up", &mut look.up),
                ] {
                    ui.label(label);
                    claim = claim.or(active(&ui.text_edit_singleline(action), EDIT));
                    ui.end_row();
                }
                claim = claim.or(number(
                    ui,
                    "look speed",
                    &mut rig.look_speed,
                    "radians a second at a full stick, or the mouse rate its binding scales to",
                ));
            }
        });
    claim
}

/// Third person — and its arm — or first.
fn mode(ui: &mut Ui, mode: &mut FollowMode3D) -> Option<&'static str> {
    let mut claim = None;
    ui.label("view");
    ui.horizontal(|ui| {
        let third = matches!(mode, FollowMode3D::ThirdPerson { .. });
        if ui.selectable_label(third, "third person").clicked() && !third {
            *mode = FollowMode3D::ThirdPerson {
                distance: 4.0,
                arm_radius: 0.2,
            };
            claim = Some("Set follow view");
        }
        if ui.selectable_label(!third, "first person").clicked() && third {
            *mode = FollowMode3D::FirstPerson;
            claim = Some("Set follow view");
        }
    });
    ui.end_row();
    if let FollowMode3D::ThirdPerson {
        distance,
        arm_radius,
    } = mode
    {
        claim = claim.or(number(ui, "distance", distance, "metres behind the pivot"));
        claim = claim.or(number(
            ui,
            "arm radius",
            arm_radius,
            "how far the camera keeps from a wall",
        ));
    }
    claim
}

fn vector(ui: &mut Ui, label: &str, value: &mut Vec3, hint: &str) -> Option<&'static str> {
    ui.label(label).on_hover_text(hint);
    let mut claim = None;
    ui.horizontal(|ui| {
        for axis in [&mut value.x, &mut value.y, &mut value.z] {
            claim = claim.or(active(
                &ui.add(DragValue::new(axis).speed(0.01).suffix(" m")),
                EDIT,
            ));
        }
    });
    ui.end_row();
    claim
}

/// A pair of angles stored in radians, edited in degrees.
fn degrees(ui: &mut Ui, label: &str, value: &mut Vec2, hint: &str) -> Option<&'static str> {
    ui.label(label).on_hover_text(hint);
    let mut claim = None;
    ui.horizontal(|ui| {
        for axis in [&mut value.x, &mut value.y] {
            let mut shown = axis.to_degrees();
            let response = ui.add(
                DragValue::new(&mut shown)
                    .speed(0.5)
                    .range(-180.0..=180.0)
                    .suffix("°"),
            );
            if response.changed() {
                *axis = shown.to_radians();
            }
            claim = claim.or(active(&response, EDIT));
        }
    });
    ui.end_row();
    claim
}
