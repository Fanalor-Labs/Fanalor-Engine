//! A client's map in the Network window: its replicated entities as dots
//! over the server's.

use fanalor_core::egui::{self, Color32, Sense, Ui, Vec2};
use fanalor_core::{Headless, UiFrame};
use fanalor_scene::{Replicated, Transform2D};

/// A client's map of its replicated entities, in points.
const MAP: f32 = 120.0;

/// The client's replicated entities as dots, framed on the server's: a
/// lagging or missing one shows as a dot apart from the rest. With
/// interest management, a circle round each of the client's interest
/// points: the radius it is sent the world within.
pub(super) fn map(ui: &mut Ui, client: &Headless, frame: &UiFrame<'_>) {
    let positions = |world: &fanalor_ecs::World| -> Vec<fanalor_render::glam::Vec2> {
        world
            .query::<Replicated>()
            .filter_map(|(entity, _)| world.get::<Transform2D>(entity))
            .map(|t| t.translation)
            .collect()
    };
    let server = positions(frame.world);
    let seen = positions(client.world());
    let (min, max) = server.iter().chain(&seen).fold(
        (
            fanalor_render::glam::Vec2::splat(f32::MAX),
            fanalor_render::glam::Vec2::splat(f32::MIN),
        ),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(MAP), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    if seen.is_empty() && server.is_empty() {
        return;
    }
    let span = (max - min).max(fanalor_render::glam::Vec2::splat(1.0));
    let to_screen = |p: fanalor_render::glam::Vec2| {
        let t = (p - min) / span;
        egui::pos2(
            rect.left() + 6.0 + t.x * (MAP - 12.0),
            rect.bottom() - 6.0 - t.y * (MAP - 12.0),
        )
    };
    let server_side = frame.net.replication().and_then(|r| r.server());
    if let (Some(replication), Some(peer)) = (server_side, client.net().local_id()) {
        if let Some(interest) = replication.interest() {
            // The map scales each axis to fit, so a circle of the world
            // is an ellipse on it.
            let radius = Vec2::new(
                interest.radius / span.x * (MAP - 12.0),
                interest.radius / span.y * (MAP - 12.0),
            );
            let stroke = egui::Stroke::new(1.0, ui.visuals().weak_text_color());
            // The map is of 2D entities, so of 2D points; a 3D point has
            // no place on it (stage 156 gives the window 3D).
            let points = replication
                .interest_points(peer)
                .iter()
                .filter_map(|p| match p {
                    fanalor_core::replication::InterestPoint::D2(at) => Some(*at),
                    fanalor_core::replication::InterestPoint::D3(_) => None,
                });
            for point in points {
                painter.add(egui::Shape::ellipse_stroke(
                    to_screen(point),
                    radius,
                    stroke,
                ));
            }
        }
    }
    for p in &server {
        painter.circle_filled(to_screen(*p), 4.0, Color32::from_gray(90));
    }
    for p in &seen {
        painter.circle_filled(to_screen(*p), 2.5, ui.visuals().selection.bg_fill);
    }
}
