//! A bone's link to the bone above: a ball, a hinge or held fixed, with
//! its axis and limits — the 3D joint section's own rows.

use fanalor_core::egui::{self, Ui};
use fanalor_render::glam::Vec3;
use fanalor_scene::RagdollLink3D;

use super::super::joint::rows::{degrees, toggle};
use super::super::joint3d::rows::{axis, cone};

/// The kinds offered, in the order the dropdown lists them.
const KINDS: [&str; 3] = ["Ball", "Hinge", "Fixed"];

/// The cone a ball's limit starts at when switched on: 45°.
const CONE: f32 = std::f32::consts::FRAC_PI_4;

fn kind_of(link: &RagdollLink3D) -> &'static str {
    match link {
        RagdollLink3D::Ball { .. } => "Ball",
        RagdollLink3D::Hinge { .. } => "Hinge",
        RagdollLink3D::Fixed => "Fixed",
    }
}

/// `kind` with the axis `link` had, if it had one: a ball made a hinge
/// keeps its line.
fn converted(link: &RagdollLink3D, kind: &str) -> RagdollLink3D {
    let line = match *link {
        RagdollLink3D::Ball { axis, .. } | RagdollLink3D::Hinge { axis, .. } => Some(axis),
        RagdollLink3D::Fixed => None,
    };
    match kind {
        "Ball" => RagdollLink3D::ball(line.unwrap_or(Vec3::NEG_Y)),
        "Hinge" => RagdollLink3D::Hinge {
            axis: line.unwrap_or(Vec3::X),
            limit: None,
        },
        _ => RagdollLink3D::Fixed,
    }
}

/// The link's rows, in the bone's grid; whether one was edited.
pub(super) fn show(ui: &mut Ui, link: &mut RagdollLink3D) -> Option<&'static str> {
    ui.label("link")
        .on_hover_text("how it is held to the bone above; the root bone's is not read");
    let mut kind = kind_of(link);
    egui::ComboBox::from_id_salt("ragdoll3d_link")
        .selected_text(kind)
        .show_ui(ui, |ui| {
            for option in KINDS {
                ui.selectable_value(&mut kind, option, option);
            }
        });
    ui.end_row();
    let mut claim = None;
    if kind != kind_of(link) {
        *link = converted(link, kind);
        claim = Some("Change ragdoll link");
    }
    match link {
        RagdollLink3D::Ball {
            axis: line,
            cone_limit,
            twist_limit,
        } => {
            claim = claim.or(axis(
                ui,
                "axis",
                "the cone's centre line and what the twist turns about, in the parent \
                 bone's joint's space",
                line,
            ));
            claim = claim.or(cone(ui, cone_limit, CONE));
            claim = claim.or(toggle(
                ui,
                "twist",
                "how far it may twist about the axis, from the rest",
                "joint_limit",
                twist_limit,
            ));
            if let Some(limit) = twist_limit {
                claim = claim.or(degrees(ui, "lower", &mut limit.lower));
                claim = claim.or(degrees(ui, "upper", &mut limit.upper));
            }
        }
        RagdollLink3D::Hinge { axis: line, limit } => {
            claim = claim.or(axis(
                ui,
                "axis",
                "what it turns about, in the parent bone's joint's space",
                line,
            ));
            claim = claim.or(toggle(
                ui,
                "limit",
                "how far it may turn about the axis, from the rest",
                "joint_limit",
                limit,
            ));
            if let Some(limit) = limit {
                claim = claim.or(degrees(ui, "lower", &mut limit.lower));
                claim = claim.or(degrees(ui, "upper", &mut limit.upper));
            }
        }
        RagdollLink3D::Fixed => {}
    }
    claim
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_changed_kind_keeps_its_line() {
        let ball = RagdollLink3D::ball(Vec3::Y);
        assert_eq!(
            converted(&ball, "Hinge"),
            RagdollLink3D::Hinge {
                axis: Vec3::Y,
                limit: None
            }
        );
        assert_eq!(
            converted(&RagdollLink3D::Fixed, "Ball"),
            RagdollLink3D::default()
        );
        assert_eq!(converted(&ball, "Fixed"), RagdollLink3D::Fixed);
    }
}
