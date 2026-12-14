//! The events lane: a row under the ruler with the clip's events as flags
//! on its strip of time — added at the playhead, dragged in time, named in
//! a popup ([`event_popup`](super::event_popup)), deleted by a right
//! click. Unity's Animation window's event row.

use fanalor_core::egui::{self, pos2, vec2, Pos2, Rect, Sense, Stroke, Ui};
use fanalor_scene::{AnimationClip, ClipEvent};

use super::event_popup;
use super::ruler::{playhead, Scale};
use super::strip::{LABELS, ROW};
use crate::timeline::Timeline;

/// What a new event is called until it is named.
const NEW_NAME: &str = "event";

/// The lane. Answers whether the clip changed.
pub(super) fn show(
    ui: &mut Ui,
    timeline: &mut Timeline,
    clip: &mut AnimationClip,
    scale: Scale,
) -> bool {
    let (row, background) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let strip = Rect::from_min_max(pos2(row.left() + LABELS, row.top()), row.max);
    ui.painter().text(
        pos2(row.left() + 4.0, row.center().y),
        egui::Align2::LEFT_CENTER,
        format!("events · {}", clip.events.len()),
        egui::TextStyle::Small.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    let mut changed = false;
    let mut opened = false;
    let add = Rect::from_min_size(
        pos2(row.left() + LABELS - 34.0, row.top() + 1.0),
        vec2(30.0, ROW - 2.0),
    );
    if ui
        .put(add, egui::Button::new("add").small())
        .on_hover_text(
            "an event at the playhead, named in its popup; drag a flag to move it, \
             right-click to delete it",
        )
        .clicked()
    {
        timeline.event = Some(insert(&mut clip.events, timeline.playhead));
        opened = true;
        changed = true;
    }
    ui.painter()
        .rect_filled(strip, 2.0, ui.visuals().extreme_bg_color);
    if background.clicked() {
        if let Some(at) = background
            .interact_pointer_pos()
            .filter(|p| strip.contains(*p))
        {
            timeline.playhead = scale.time(at.x);
            timeline.event = None;
        }
    }

    let mut dropped = None;
    let mut deleted = None;
    let mut anchor = None;
    for (e, event) in clip.events.iter_mut().enumerate() {
        let at = pos2(scale.x(event.time), strip.center().y);
        let rect = Rect::from_center_size(at, vec2(10.0, ROW - 2.0));
        let response = ui
            .interact(
                rect,
                ui.id().with(("timeline_event", e)),
                Sense::click_and_drag(),
            )
            .on_hover_text(label(event));
        if response.clicked() || response.drag_started() {
            timeline.event = Some(e);
            timeline.playhead = event.time;
            opened |= response.clicked();
        }
        if response.dragged() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let time = scale.time(pointer.x);
                if time != event.time {
                    event.time = time;
                    timeline.playhead = time;
                    changed = true;
                }
            }
        }
        // In order once let go, as a key is: the index is the drag's id.
        if response.drag_stopped() {
            dropped = Some((e, event.time));
        }
        if response.secondary_clicked() {
            deleted = Some(e);
        }
        let selected = timeline.event == Some(e);
        if selected {
            anchor = Some(rect);
        }
        flag(ui, at, selected, response.hovered());
    }
    playhead(ui, strip, scale, timeline.playhead);
    if let Some((e, time)) = dropped {
        timeline.event = Some(resort(&mut clip.events, e, time));
    }
    if let Some(e) = deleted {
        clip.events.remove(e);
        timeline.event = None;
        changed = true;
    }
    match anchor.filter(|_| deleted.is_none()) {
        Some(anchor) => changed |= event_popup::show(ui, timeline, clip, anchor, opened),
        None => timeline.event_popup = false,
    }
    changed
}

/// What a flag says on hover: the event's name, its argument, and the
/// sound it plays.
fn label(event: &ClipEvent) -> String {
    let mut text = format!("{} at {}s", event.name, event.time);
    if !event.arg.is_empty() {
        text.push_str(&format!(" ({})", event.arg));
    }
    if let Some(clip) = event.sound.as_ref().and_then(|s| s.clip.as_ref()) {
        text.push_str(&format!("\nplays {}", clip.as_str()));
    }
    text
}

/// A new event at `time`, after any already there. Answers its index.
pub(super) fn insert(events: &mut Vec<ClipEvent>, time: f32) -> usize {
    let at = events.partition_point(|e| e.time <= time);
    events.insert(at, ClipEvent::new(time, NEW_NAME));
    at
}

/// Puts the event at `index`, now at `time`, back in order — after any
/// other at that time. Answers where it went.
pub(super) fn resort(events: &mut Vec<ClipEvent>, index: usize, time: f32) -> usize {
    let event = events.remove(index);
    let at = events.partition_point(|e| e.time <= time);
    events.insert(at, event);
    at
}

/// A flag: a staff with a pennant, at `at`.
fn flag(ui: &Ui, at: Pos2, selected: bool, hovered: bool) {
    let colour = if selected {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().strong_text_color()
    };
    let width = if hovered { 2.0 } else { 1.5 };
    let top = at + vec2(0.0, -7.0);
    let painter = ui.painter();
    painter.line_segment([top, at + vec2(0.0, 7.0)], Stroke::new(width, colour));
    let pennant = vec![top, top + vec2(6.0, 2.5), top + vec2(0.0, 5.0)];
    painter.add(egui::Shape::convex_polygon(pennant, colour, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(events: &[ClipEvent]) -> Vec<f32> {
        events.iter().map(|e| e.time).collect()
    }

    #[test]
    fn an_event_is_added_at_the_playhead_and_kept_in_order_when_moved() {
        let mut events = vec![ClipEvent::new(0.25, "a"), ClipEvent::new(0.75, "b")];
        assert_eq!(insert(&mut events, 0.5), 1);
        assert_eq!(insert(&mut events, 0.75), 3, "after one already there");
        assert_eq!(times(&events), [0.25, 0.5, 0.75, 0.75]);
        assert_eq!(events[1].name, NEW_NAME);

        events[0].time = 0.8;
        assert_eq!(resort(&mut events, 0, 0.8), 3);
        assert_eq!(times(&events), [0.5, 0.75, 0.75, 0.8]);
        assert_eq!(events[3].name, "a", "the event moved, with its name");
    }
}
