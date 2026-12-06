//! The box drawn over the 3D view to select what it takes in: the 2D
//! view's marquee in 3D. A left drag that starts on the picture (not with
//! Alt, which orbits) draws a box on screen; on release it takes in every
//! 3D entity whose world box lies wholly inside the box's sub-frustum —
//! the part of the view's frustum the box covers — or, with no mesh,
//! whose origin does. The 2D rule, Figma's rather than Unity's "touches":
//! a box across a level must not take the ground every time. Furthest
//! first, so the nearest is the primary; Shift or Ctrl at the release adds.
//!
//! On the CPU, not through the ID pass: a box takes in what is inside it
//! whether or not something in front hides it, as in 2D.

use fanalor_core::egui::{Color32, Modifiers, PointerButton, Pos2, Rect, Response, Stroke, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, Vec2, Vec3, Vec4};
use fanalor_render::render3d::{Frustum, View3D};
use fanalor_scene::{hierarchy, SceneId, Transform3D};

use super::bounds::{entity_box, MeshBounds};

/// The box's blue-white, as the 2D marquee's.
const COLOR: Color32 = Color32::from_rgba_premultiplied(140, 186, 230, 230);

/// The fill inside the box: faint, so what it covers stays visible.
const FILL: Color32 = Color32::from_rgba_premultiplied(30, 40, 50, 40);

/// A box being drawn, from where its drag started; points, egui's frame.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Marquee3D {
    from: Option<Pos2>,
    to: Pos2,
}

/// A box let go of: what it took in, the primary last, and whether to add
/// it to the selection rather than replace it.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken3D {
    /// What it took in, furthest first.
    pub entities: Vec<Entity>,
    /// Shift or Ctrl was held at the release.
    pub extend: bool,
}

impl Marquee3D {
    /// Starts a box on a left drag over `scene` without Alt, follows it,
    /// and on the release answers what it took in of `world` through
    /// `view` (the view's camera at its aspect), each mesh's box read
    /// through `bounds`.
    pub fn update(
        &mut self,
        scene: &Response,
        world: &World,
        view: &View3D,
        bounds: MeshBounds<'_>,
    ) -> Option<Taken3D> {
        let modifiers = scene.ctx.input(|i| i.modifiers);
        if self.from.is_none() {
            if modifiers.alt || !scene.drag_started_by(PointerButton::Primary) {
                return None;
            }
            let pressed = scene
                .ctx
                .input(|i| i.pointer.press_origin())
                .or(scene.interact_pointer_pos())?;
            self.from = Some(pressed);
            self.to = pressed;
        }
        if let Some(pointer) = scene.interact_pointer_pos().or(scene.hover_pos()) {
            self.to = pointer;
        }
        if scene.is_pointer_button_down_on() {
            return None;
        }
        let from = self.from.take()?;
        Some(Taken3D {
            entities: within(
                world,
                (view, scene.rect),
                Rect::from_two_pos(from, self.to),
                bounds,
            ),
            extend: extend(modifiers),
        })
    }

    /// Lets go of the box without taking anything.
    pub fn cancel(&mut self) {
        self.from = None;
    }

    /// The box being drawn, if any, over `rect`.
    pub fn draw(&self, ui: &Ui, rect: Rect) {
        let Some(from) = self.from else {
            return;
        };
        let painter = ui.painter_at(rect);
        let area = Rect::from_two_pos(from, self.to);
        painter.rect_filled(area, 0.0, FILL);
        painter.rect_stroke(
            area,
            0.0,
            Stroke::new(1.0, COLOR),
            fanalor_core::egui::StrokeKind::Inside,
        );
    }
}

/// Whether the keys held add to the selection.
fn extend(modifiers: Modifiers) -> bool {
    modifiers.shift || modifiers.command
}

/// The part of `view_projection`'s frustum inside the screen box from
/// `ndc_min` to `ndc_max` (normalised device coordinates): its frustum
/// cropped, x and y scaled so the box fills clip space. `None` for a box
/// with no area.
pub fn sub_frustum(view_projection: Mat4, ndc_min: Vec2, ndc_max: Vec2) -> Option<Frustum> {
    let (min, max) = (ndc_min.min(ndc_max), ndc_min.max(ndc_max));
    let size = max - min;
    if !(size.x > 1.0e-6 && size.y > 1.0e-6 && size.is_finite()) {
        return None;
    }
    let scale = Vec2::splat(2.0) / size;
    let centre = (min + max) * 0.5;
    let crop = Mat4::from_cols(
        Vec4::new(scale.x, 0.0, 0.0, 0.0),
        Vec4::new(0.0, scale.y, 0.0, 0.0),
        Vec4::Z,
        Vec4::new(-scale.x * centre.x, -scale.y * centre.y, 0.0, 1.0),
    );
    Some(Frustum::from_view_projection(crop * view_projection))
}

/// The 3D entities of `world` the screen box `area` takes in, seen through
/// `view` drawn into `rect`: those whose mesh's box (read through
/// `bounds`) — its eight corners, placed in the world — lies wholly inside
/// the box's sub-frustum, or with no mesh whose origin does; furthest
/// first.
pub fn within(
    world: &World,
    (view, rect): (&View3D, Rect),
    area: Rect,
    bounds: MeshBounds<'_>,
) -> Vec<Entity> {
    let ndc = |p: Pos2| {
        Vec2::new(
            2.0 * (p.x - rect.left()) / rect.width().max(1.0) - 1.0,
            1.0 - 2.0 * (p.y - rect.top()) / rect.height().max(1.0),
        )
    };
    let Some(frustum) = sub_frustum(view.view_projection(), ndc(area.min), ndc(area.max)) else {
        return Vec::new();
    };
    let mut taken: Vec<(f32, Entity)> = Vec::new();
    for (entity, _) in world.query::<Transform3D>() {
        if world.get::<SceneId>(entity).is_none() {
            continue;
        }
        let matrix = hierarchy::world_matrix_3d(world, entity);
        let local = entity_box(world, entity, bounds);
        let corners = (0..8).map(|i| {
            let pick = |bit: usize, axis: usize| {
                if i & bit == 0 {
                    local.min[axis]
                } else {
                    local.max[axis]
                }
            };
            matrix.transform_point3(Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
        });
        let mut inside = true;
        for corner in corners {
            if !(corner.is_finite() && frustum.contains(corner)) {
                inside = false;
                break;
            }
        }
        if inside {
            taken.push((view.depth(Vec3::from(matrix.translation)), entity));
        }
    }
    taken.sort_by(|a, b| b.0.total_cmp(&a.0));
    taken.into_iter().map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests;
