//! A decal: its box, what it lays and how, what takes it and how long it
//! lasts.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::{Decal3D, DecalMark3D};

use super::mixed::{self, Fields};
use super::path_field::{self, PathEdit};
use super::{active, light_layers};

/// A ring's line as it is first chosen, and the life a decal is first
/// given: metres and seconds.
const FIRST_WIDTH: f32 = 0.1;
const FIRST_LIFETIME: f32 = 10.0;

/// Every field of `decal`; what to call the edit in progress, if any. What
/// it cannot draw with is under them.
pub(super) fn show(ui: &mut Ui, decal: &mut Decal3D, fields: Fields<'_>) -> Option<&'static str> {
    ui.label(RichText::new(Decal3D::NAME).strong())
        .on_hover_text(
            "a picture, a disc or a ring laid down the entity's −Y over the opaque and masked \
             meshes in its box, before the light falls on them",
        );
    let mut claim = egui::Grid::new("decal3d")
        .num_columns(2)
        .show(ui, |ui| {
            let what = mark(ui, decal, fields);
            let how = numbers(ui, decal, fields);
            what.or(how).or(lifetime(ui, decal, fields))
        })
        .inner;
    claim = claim.or(light_layers::show(
        ui,
        "decal3d_layers",
        "laid on these layers",
        "laid only on meshes on one of these light layers",
        &mut decal.layers,
    ));
    if let Some(problem) = decal.problem() {
        let text = RichText::new(problem).color(ui.visuals().error_fg_color);
        ui.label(text.small());
    }
    claim
}

/// A number dragged between 0 and `most`; one past them in the file — a
/// box's negative side is as good as its positive one — is shown and stays
/// until it is dragged.
fn number(value: &mut f32, speed: f64, most: f32) -> DragValue<'_> {
    DragValue::new(value)
        .speed(speed)
        .range(0.0..=most)
        .clamp_existing_to_range(false)
}

fn label(mark: &DecalMark3D) -> &'static str {
    match mark {
        DecalMark3D::Disc => "disc",
        DecalMark3D::Ring { .. } => "ring",
        DecalMark3D::Picture(_) => "picture",
    }
}

/// What it lays: one of the built-in shapes, or the picture typed.
fn mark(ui: &mut Ui, decal: &mut Decal3D, fields: Fields<'_>) -> Option<&'static str> {
    let mut claim = None;
    mixed::label(ui, "shows", fields.field("mark"));
    egui::ComboBox::from_id_salt("decal3d_mark")
        .selected_text(label(&decal.mark))
        .show_ui(ui, |ui| {
            let ring = DecalMark3D::Ring { width: FIRST_WIDTH };
            for shape in [DecalMark3D::Disc, ring] {
                let same = label(&shape) == label(&decal.mark);
                if ui.selectable_label(same, label(&shape)).clicked() && !same {
                    decal.mark = shape;
                    claim = Some("Set decal mark");
                }
            }
        });
    ui.end_row();

    if let DecalMark3D::Ring { width } = &mut decal.mark {
        ui.label("line").on_hover_text("how wide, drawn inward");
        let drag = number(width, 0.005, f32::MAX);
        claim = claim.or(active(&ui.add(drag.suffix(" m")), "Set decal ring"));
        ui.end_row();
    }

    ui.label("picture")
        .on_hover_text("its top toward the box's −Z; none shows the disc or the ring");
    let committed = match &decal.mark {
        DecalMark3D::Picture(path) => path.as_str().to_owned(),
        _ => String::new(),
    };
    match path_field::show(ui, "decal3d_picture", "textures/scorch.png", &committed) {
        Some(PathEdit::Set(path)) => {
            decal.mark = DecalMark3D::Picture(path);
            claim = Some("Set decal picture");
        }
        Some(PathEdit::Cleared) if !committed.is_empty() => {
            decal.mark = DecalMark3D::Disc;
            claim = Some("Clear decal picture");
        }
        _ => {}
    }
    ui.end_row();
    claim
}

/// Its box, its colour and how it covers.
fn numbers(ui: &mut Ui, decal: &mut Decal3D, fields: Fields<'_>) -> Option<&'static str> {
    let mut claim = None;
    ui.label("size")
        .on_hover_text("metres: across, how deep it reaches (half above, half under), along");
    ui.horizontal(|ui| {
        let size = &mut decal.size;
        for (at, side) in [&mut size.x, &mut size.y, &mut size.z]
            .into_iter()
            .enumerate()
        {
            let drag = number(side, 0.01, f32::MAX);
            let path = vec![Step::Field("size"), Step::Index(at)];
            let response = mixed::drag(ui, drag, fields, path);
            claim = claim.or(active(&response, "Set decal size"));
        }
    });
    ui.end_row();

    mixed::label(ui, "colour", fields.field("color"));
    let popup = ui.auto_id_with("popup");
    let response = crate::panels::colour_edit::rgb(ui, &mut decal.color);
    if fields.field("color") {
        crate::panels::colour_edit::mark_mixed(ui, &response);
    }
    if egui::Popup::is_id_open(ui.ctx(), popup) || response.changed() {
        claim = claim.or(Some("Set decal colour"));
    }
    ui.end_row();

    for (name, hover, value, field, most, edit) in [
        (
            "opacity",
            "how much of the surface it covers, multiplying its picture's alpha",
            &mut decal.opacity,
            "opacity",
            1.0,
            "Set decal opacity",
        ),
        (
            "emission",
            "how many times its colour it gives off as light: above 0 it shows in the dark",
            &mut decal.emission,
            "emission",
            f32::MAX,
            "Set decal emission",
        ),
        (
            "normal fade",
            "how much a face loses of it for being turned away from the box's top: at 0 a wall \
             in the box takes it too",
            &mut decal.normal_fade,
            "normal_fade",
            1.0,
            "Set decal normal fade",
        ),
    ] {
        ui.label(name).on_hover_text(hover);
        let drag = number(value, 0.01, most);
        let response = mixed::drag(ui, drag, fields, vec![Step::Field(field)]);
        claim = claim.or(active(&response, edit));
        ui.end_row();
    }

    ui.label("order")
        .on_hover_text("which covers which where two meet: the higher");
    let drag = DragValue::new(&mut decal.order).speed(0.05);
    let response = mixed::drag(ui, drag, fields, vec![Step::Field("order")]);
    claim = claim.or(active(&response, "Set decal order"));
    ui.end_row();
    claim
}

/// How long it lasts, and the last seconds it fades over.
fn lifetime(ui: &mut Ui, decal: &mut Decal3D, fields: Fields<'_>) -> Option<&'static str> {
    let mut claim = None;
    mixed::label(ui, "lifetime", fields.field("lifetime"))
        .on_hover_text("seconds of play until its entity is despawned; off, it stays");
    ui.horizontal(|ui| {
        let mut ends = decal.lifetime.is_some();
        if ui.checkbox(&mut ends, "").changed() {
            decal.lifetime = ends.then_some(FIRST_LIFETIME);
            claim = Some("Set decal lifetime");
        }
        if let Some(seconds) = &mut decal.lifetime {
            let drag = number(seconds, 0.1, f32::MAX);
            claim = claim.or(active(&ui.add(drag.suffix(" s")), "Set decal lifetime"));
        }
    });
    ui.end_row();

    if decal.lifetime.is_some() {
        ui.label("fade out")
            .on_hover_text("how many of its last seconds it fades over");
        let drag = number(&mut decal.fade_out, 0.05, f32::MAX).suffix(" s");
        let response = mixed::drag(ui, drag, fields, vec![Step::Field("fade_out")]);
        claim = claim.or(active(&response, "Set decal fade"));
        ui.end_row();
    }
    claim
}

#[cfg(test)]
mod tests {
    use fanalor_assets::AssetPath;
    use fanalor_core::egui::Context;
    use fanalor_ecs::World;
    use fanalor_render::glam::Vec3;
    use fanalor_scene::ComponentRegistry;

    use super::*;
    use crate::multi_edit::MultiEdit;

    #[test]
    fn showing_one_changes_nothing() {
        let path = AssetPath::new("marks/foot.png").expect("valid");
        let odd = Decal3D {
            size: Vec3::new(-2.0, 1.0 / 3.0, 1.0e-7),
            color: [0.1, 7.0, 0.0],
            opacity: 1.7,
            emission: -0.5,
            normal_fade: 3.1,
            lifetime: Some(-1.0),
            fade_out: -0.123_456,
            ..Decal3D::ring(1.0, -0.2)
        };
        let whole = Decal3D::picture(path, Vec3::new(0.32, 0.5, 0.64));
        let mut world = World::new();
        let entity = world.spawn();
        let registry = ComponentRegistry::with_defaults();
        let multi = MultiEdit::begin(&world, &registry, entity, [entity]);
        for kept in [odd, whole, Decal3D::default()] {
            let mut decal = kept.clone();
            let ctx = Context::default();
            for _ in 0..2 {
                let _ = ctx.run_ui(Default::default(), |ui| {
                    let fields = Fields::of(&multi, Decal3D::NAME);
                    assert_eq!(show(ui, &mut decal, fields), None);
                });
                assert_eq!(decal, kept);
            }
        }
    }
}
