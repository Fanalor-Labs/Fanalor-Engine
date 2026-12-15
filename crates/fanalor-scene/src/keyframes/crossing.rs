//! Which of a clip's events a clock passed in one frame, in the order it
//! passed them, and how far through the frame each was.
//!
//! Played forward, a frame fires the events in `(previous, now]`; a wrap
//! fires the end's, then the start's; one move over several loops fires
//! each crossing; a clock's first move fires the events where it starts
//! too, so a clip started from 0 fires its events at 0. Backwards, a frame
//! fires `[now, previous)` in reverse. A clock that did not move fires
//! nothing — a pause, a seek, a scrub.
//!
//! Exact across frames: a frame ends where the clock stored its time —
//! the same float, wrapped by the same `rem_euclid` — and the next starts
//! there with the other side of the same comparison, so an event on a
//! frame's boundary fires in exactly one of the two.

use fanalor_assets::ClipEvent;

use super::clock::Moved;

/// The most events one move fires through the loops it passes whole: a
/// clock run absurdly fast — a speed of thousands on a short clip with
/// many events — fires the loops that fit and drops the rest of that
/// frame's whole loops, so a frame's crossings stay bounded whatever the
/// delta. The partial loops at either end fire as ever: at most the
/// clip's events each.
pub(super) const MAX_WHOLE_CROSSINGS: usize = 1000;

/// A clock's move over a frame, in the units it loops in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    /// Where it was and where the frame took it, unwrapped.
    pub moved: Moved,
    /// The loop's length in those units: a clip's seconds, or 1 for a
    /// synced set's phase. Zero or less has no cycle.
    pub length: f32,
    /// Whether the end wraps to the start; otherwise the move is clamped
    /// to `0..=length`.
    pub looping: bool,
    /// Whether this is its first move since it started: an event where it
    /// starts fires too.
    pub fresh: bool,
}

/// Calls `each(index, fraction)` for every one of `events` (in time
/// order) that `span` crosses, in the order it crosses them, `fraction`
/// being how far through the frame's move it is (`0..=1`). `place` is
/// where an event's time is on the clock: a clip's seconds clamped to its
/// length, or that share of it for a phase.
pub(super) fn crossed(
    events: &[ClipEvent],
    span: &Span,
    place: impl Fn(f32) -> f32,
    mut each: impl FnMut(usize, f32),
) {
    let Moved { from, to } = span.moved;
    let travel = to - from;
    if events.is_empty() || travel == 0.0 || !travel.is_finite() {
        return;
    }
    let length = span.length;
    if length <= 0.0 || length.is_nan() {
        // No cycle to move through: its events are all at its start.
        if span.fresh {
            (0..events.len()).for_each(|i| each(i, 0.0));
        }
        return;
    }
    let reach = travel.abs();
    let fraction = |distance: f32| (distance / reach).clamp(0.0, 1.0);
    let at = |i: usize| place(events[i].time);
    let fresh = span.fresh;
    if !span.looping {
        if travel > 0.0 {
            let end = to.min(length);
            for i in 0..events.len() {
                let p = at(i);
                if (p > from || (fresh && p == from)) && p <= end {
                    each(i, fraction(p - from));
                }
            }
        } else {
            let end = to.max(0.0);
            for i in (0..events.len()).rev() {
                let p = at(i);
                if (p < from || (fresh && p == from)) && p >= end {
                    each(i, fraction(from - p));
                }
            }
        }
        return;
    }
    // Where the clock was in its loop — kept as it is at the end itself,
    // where a backwards wrap can leave it — and where it wraps to now, as
    // the clock wraps it.
    let start = if (0.0..=length).contains(&from) {
        from
    } else {
        from.rem_euclid(length)
    };
    let end = to.rem_euclid(length);
    let loops = (((to - end) - (from - start)) / length).round().abs();
    let loops = if loops.is_finite() { loops as usize } else { 0 };
    let middle = loops
        .saturating_sub(1)
        .min(MAX_WHOLE_CROSSINGS / events.len());
    if travel > 0.0 {
        let first_end = if loops == 0 { end } else { length };
        for i in 0..events.len() {
            let p = at(i);
            if (p > start || (fresh && p == start)) && p <= first_end {
                each(i, fraction(p - start));
            }
        }
        if loops == 0 {
            return;
        }
        for j in 1..=middle {
            let base = j as f32 * length - start;
            (0..events.len()).for_each(|i| each(i, fraction(base + at(i))));
        }
        let base = loops as f32 * length - start;
        for i in 0..events.len() {
            let p = at(i);
            if p <= end {
                each(i, fraction(base + p));
            }
        }
    } else {
        let first_end = if loops == 0 { end } else { 0.0 };
        for i in (0..events.len()).rev() {
            let p = at(i);
            if (p < start || (fresh && p == start)) && p >= first_end {
                each(i, fraction(start - p));
            }
        }
        if loops == 0 {
            return;
        }
        for j in 1..=middle {
            let base = start + j as f32 * length;
            (0..events.len())
                .rev()
                .for_each(|i| each(i, fraction(base - at(i))));
        }
        let base = start + loops as f32 * length;
        for i in (0..events.len()).rev() {
            let p = at(i);
            if p >= end {
                each(i, fraction(base - p));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(times: &[f32]) -> Vec<ClipEvent> {
        times
            .iter()
            .map(|&t| ClipEvent::new(t, format!("{t}")))
            .collect()
    }

    fn fired(events: &[ClipEvent], span: Span) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        crossed(events, &span, |t| t, |i, f| out.push((events[i].time, f)));
        out
    }

    fn span(from: f32, to: f32, looping: bool, fresh: bool) -> Span {
        Span {
            moved: Moved { from, to },
            length: 1.0,
            looping,
            fresh,
        }
    }

    #[test]
    fn a_wrap_fires_the_end_then_the_start() {
        let both = events(&[0.0, 0.5, 1.0]);
        let times: Vec<f32> = fired(&both, span(0.9, 1.1, true, false))
            .iter()
            .map(|e| e.0)
            .collect();
        assert_eq!(times, [1.0, 0.0]);
        let back: Vec<f32> = fired(&both, span(0.1, -0.1, true, false))
            .iter()
            .map(|e| e.0)
            .collect();
        assert_eq!(back, [0.0, 1.0], "backwards: the start, then the end");
    }

    #[test]
    fn a_boundary_fires_in_exactly_one_frame() {
        let one = events(&[0.5]);
        assert_eq!(fired(&one, span(0.25, 0.5, true, false)).len(), 1);
        assert_eq!(fired(&one, span(0.5, 0.75, true, false)).len(), 0);
        assert_eq!(fired(&one, span(0.75, 0.5, true, false)).len(), 1);
        assert_eq!(fired(&one, span(0.5, 0.25, true, false)).len(), 0);
    }

    #[test]
    fn a_clip_that_does_not_loop_fires_up_to_its_end_once() {
        let end = events(&[1.0]);
        let at_end = fired(&end, span(0.8, 1.6, false, false));
        assert_eq!(at_end.len(), 1);
        assert!((at_end[0].1 - 0.25).abs() < 1e-6, "{at_end:?}");
        assert!(fired(&end, span(1.0, 1.6, false, false)).is_empty());
        let start = events(&[0.0]);
        assert_eq!(fired(&start, span(0.0, 0.1, false, true)).len(), 1);
        assert!(fired(&start, span(0.0, 0.1, false, false)).is_empty());
        assert!(
            fired(&start, span(0.0, 0.0, false, true)).is_empty(),
            "no move"
        );
    }

    #[test]
    fn a_move_past_many_loops_fires_each_crossing_with_its_place_in_the_frame() {
        let one = events(&[0.5]);
        let all = fired(&one, span(0.0, 4.0, true, false));
        let fractions: Vec<f32> = all.iter().map(|e| e.1).collect();
        assert_eq!(fractions, [0.125, 0.375, 0.625, 0.875]);
    }

    #[test]
    fn a_huge_move_on_a_clip_with_many_events_fires_a_bounded_number() {
        let many: Vec<f32> = (0..400).map(|i| i as f32 / 400.0).collect();
        let many = events(&many);
        let all = fired(&many, span(0.0, 1e6, true, false));
        // Two whole loops fit the cap, plus the partial ones at the ends.
        assert!(
            all.len() <= MAX_WHOLE_CROSSINGS + 2 * many.len(),
            "{}",
            all.len()
        );
        assert_eq!(all.len(), 2 * 400 + 399 + 1, "{}", all.len());
        let backwards = fired(&many, span(0.0, -1e6, true, false));
        assert!(backwards.len() <= MAX_WHOLE_CROSSINGS + 2 * many.len());
    }
}
