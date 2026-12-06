//! A client's maps in the Network window: its replicated entities as dots
//! over the server's, one map per dimension the session has entities of.

use fanalor_core::egui::{self, Color32, Sense, Ui, Vec2};
use fanalor_core::replication::InterestPoint;
use fanalor_core::{Headless, UiFrame};
use fanalor_ecs::World;
use fanalor_render::glam::{self, Vec3};
use fanalor_scene::{Replicated, Transform2D, Transform3D};

/// A client's map of its replicated entities, in points.
const MAP: f32 = 120.0;

/// Which world a map draws: the 2D one as it is, the 3D one from above —
/// +x to the right and −z up the map, as a top view in the 3D scene view
/// shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plane {
    D2,
    D3,
}

impl Plane {
    /// The map's caption, shown when there is more than one.
    fn caption(self) -> &'static str {
        match self {
            Self::D2 => "2D",
            Self::D3 => "3D, from above",
        }
    }

    /// Where `world`'s replicated entities of this dimension fall on it.
    fn positions(self, world: &World) -> Vec<glam::Vec2> {
        world
            .query::<Replicated>()
            .filter_map(|(entity, _)| match self {
                Self::D2 => world.get::<Transform2D>(entity).map(|t| t.translation),
                Self::D3 => world
                    .get::<Transform3D>(entity)
                    .map(|t| Self::above(t.translation)),
            })
            .collect()
    }

    /// Where an interest point falls on it, if it is of this dimension.
    fn point(self, point: &InterestPoint) -> Option<glam::Vec2> {
        match (self, point) {
            (Self::D2, InterestPoint::D2(at)) => Some(*at),
            (Self::D3, InterestPoint::D3(at)) => Some(Self::above(*at)),
            _ => None,
        }
    }

    /// A point of the 3D world seen from above.
    fn above(at: Vec3) -> glam::Vec2 {
        glam::Vec2::new(at.x, -at.z)
    }
}

/// The client's replicated entities as dots, framed on the server's: a
/// lagging or missing one shows as a dot apart from the rest. A map for
/// each dimension with replicated entities on either end (a 2D one when
/// there are none). With interest management, a circle round each of the
/// client's interest points: the radius it is sent the world within — on
/// the 3D map, its slice at the point's own height.
pub(super) fn map(ui: &mut Ui, client: &Headless, frame: &UiFrame<'_>) {
    let maps: Vec<(Plane, Vec<glam::Vec2>, Vec<glam::Vec2>)> = [Plane::D2, Plane::D3]
        .into_iter()
        .map(|plane| {
            (
                plane,
                plane.positions(frame.world),
                plane.positions(client.world()),
            )
        })
        .filter(|(_, server, seen)| !server.is_empty() || !seen.is_empty())
        .collect();
    if maps.is_empty() {
        one(ui, client, frame, Plane::D2, &[], &[]);
        return;
    }
    let captioned = maps.len() > 1 || maps.iter().any(|(plane, ..)| *plane == Plane::D3);
    ui.horizontal(|ui| {
        for (plane, server, seen) in &maps {
            ui.vertical(|ui| {
                if captioned {
                    ui.weak(plane.caption());
                }
                one(ui, client, frame, *plane, server, seen);
            });
        }
    });
}

/// One map: `server`'s positions and the client's `seen` ones on `plane`.
fn one(
    ui: &mut Ui,
    client: &Headless,
    frame: &UiFrame<'_>,
    plane: Plane,
    server: &[glam::Vec2],
    seen: &[glam::Vec2],
) {
    let (min, max) = server.iter().chain(seen).fold(
        (glam::Vec2::splat(f32::MAX), glam::Vec2::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(MAP), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    if seen.is_empty() && server.is_empty() {
        return;
    }
    let span = (max - min).max(glam::Vec2::splat(1.0));
    let to_screen = |p: glam::Vec2| {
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
            let points = replication.interest_points(peer);
            for point in points.iter().filter_map(|p| plane.point(p)) {
                painter.add(egui::Shape::ellipse_stroke(
                    to_screen(point),
                    radius,
                    stroke,
                ));
            }
        }
    }
    for p in server {
        painter.circle_filled(to_screen(*p), 4.0, Color32::from_gray(90));
    }
    for p in seen {
        painter.circle_filled(to_screen(*p), 2.5, ui.visuals().selection.bg_fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_3d_world_is_seen_from_above_with_minus_z_up_the_map() {
        let forward = Plane::above(Vec3::new(1.0, 7.0, -2.0));
        assert_eq!(forward, glam::Vec2::new(1.0, 2.0), "height drops out");
        assert_eq!(
            Plane::D3.point(&InterestPoint::D3(Vec3::new(1.0, 7.0, -2.0))),
            Some(forward)
        );
        assert_eq!(
            Plane::D3.point(&InterestPoint::D2(glam::Vec2::ONE)),
            None,
            "a 2D point has no place on the 3D map"
        );
        assert_eq!(
            Plane::D2.point(&InterestPoint::D2(glam::Vec2::ONE)),
            Some(glam::Vec2::ONE)
        );
    }
}
