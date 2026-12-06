//! The rows of each 3D joint kind's own parameters.

use fanalor_core::egui::{RichText, Ui};
use fanalor_scene::JointKind3D;

use super::super::joint::kinds::{rest_spring, slide_limit, turning_motor};
use super::super::joint::rows::{degrees, number, toggle};
use super::rows::{axis, cone};

/// The cone a ball's limit starts at when switched on: 45°.
const CONE: f32 = std::f32::consts::FRAC_PI_4;

/// The rows of `kind`'s own parameters, in the joint's grid.
pub(super) fn show(ui: &mut Ui, kind: &mut JointKind3D) -> Option<&'static str> {
    let mut claim = None;
    match kind {
        JointKind3D::Fixed => {
            note(ui, "holds a to b as they stand at the reference");
        }
        JointKind3D::Hinge {
            axis: line,
            limit,
            motor,
            spring,
        } => {
            claim = claim.or(axis(ui, "axis", "what a turns about, in b's space", line));
            claim = claim.or(toggle(
                ui,
                "limit",
                "how far a may turn about the axis, from the reference",
                "joint_limit",
                limit,
            ));
            if let Some(limit) = limit {
                claim = claim.or(degrees(ui, "lower", &mut limit.lower));
                claim = claim.or(degrees(ui, "upper", &mut limit.upper));
            }
            claim = claim.or(turning_motor(ui, motor));
            claim = claim.or(toggle(
                ui,
                "spring",
                "turns a back towards a rest angle, from the reference",
                "joint_rest_spring",
                spring,
            ));
            if let Some(spring) = spring {
                claim = claim.or(rest_spring(ui, spring, true));
            }
        }
        JointKind3D::Ball {
            axis: line,
            cone_limit,
            twist_limit,
        } => {
            claim = claim.or(axis(
                ui,
                "axis",
                "the cone's centre line and what the twist turns about, in b's space",
                line,
            ));
            claim = claim.or(cone(ui, cone_limit, CONE));
            claim = claim.or(toggle(
                ui,
                "twist",
                "how far a may twist about the axis, from the reference",
                "joint_limit",
                twist_limit,
            ));
            if let Some(limit) = twist_limit {
                claim = claim.or(degrees(ui, "lower", &mut limit.lower));
                claim = claim.or(degrees(ui, "upper", &mut limit.upper));
            }
        }
        JointKind3D::Prismatic {
            axis: line,
            limit,
            motor,
            spring,
        } => {
            claim = claim.or(axis(
                ui,
                "axis",
                "the line a slides along, in b's space",
                line,
            ));
            claim = claim.or(slide_limit(ui, limit));
            claim = claim.or(toggle(
                ui,
                "motor",
                "slides a along the axis at a speed",
                "joint_linear_motor",
                motor,
            ));
            if let Some(motor) = motor {
                claim = claim.or(number(ui, "speed /s", &mut motor.speed, -1e4..=1e4));
                claim = claim.or(number(ui, "max force", &mut motor.max_force, 0.0..=1e7));
            }
            claim = claim.or(toggle(
                ui,
                "spring",
                "pulls a along the axis towards a rest",
                "joint_rest_spring",
                spring,
            ));
            if let Some(spring) = spring {
                claim = claim.or(rest_spring(ui, spring, false));
            }
        }
        JointKind3D::Distance { min, max, spring } => {
            claim = claim.or(number(ui, "min", min, 0.0..=1e4));
            claim = claim.or(number(ui, "max", max, 0.0..=1e4));
            if *min >= *max {
                note(ui, "a rod: held at max");
            }
            claim = claim.or(toggle(
                ui,
                "spring",
                "softens the limits: a bungee rather than a rope",
                "joint_spring",
                spring,
            ));
            if let Some(spring) = spring {
                claim = claim.or(number(ui, "hertz", &mut spring.hertz, 0.0..=60.0));
                claim = claim.or(number(ui, "damping", &mut spring.damping_ratio, 0.0..=10.0));
            }
        }
        JointKind3D::Mouse {
            max_force,
            hertz,
            damping_ratio,
        } => {
            note(ui, "pulls a's anchor to b's — the target");
            claim = claim.or(number(ui, "max force", max_force, 0.0..=1e7));
            claim = claim.or(number(ui, "hertz", hertz, 0.0..=60.0));
            claim = claim.or(number(ui, "damping", damping_ratio, 0.0..=10.0));
        }
    }
    claim
}

/// A row of explanation across the grid's second column.
fn note(ui: &mut Ui, text: &str) {
    ui.label("");
    ui.label(RichText::new(text).weak());
    ui.end_row();
}
