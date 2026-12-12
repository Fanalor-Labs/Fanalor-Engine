//! The mouse's raw motion: `DeviceEvent::MouseMotion` summed over a frame,
//! apart from the cursor's movement, and read by a look action as a rate in
//! a stick's unit.
//!
//! Apart because they are different things that sometimes move together.
//! The cursor stops at the screen's edge, is accelerated by the desktop and
//! does not move at all while it is locked; the raw motion is the device's
//! own counts and keeps coming. A frame where both arrive for one push of
//! the mouse adds the push to each, once — [`Input::mouse_delta`] is only
//! ever the cursor and [`Input::mouse_motion`] only ever the device, and a
//! binding reads only the second.
//!
//! A rate, because a look action is bound beside the right stick, which is
//! one: a stick held halfway turns at half speed for as long as it is held,
//! and a game multiplies it by the frame's seconds. Motion divided by the
//! same seconds is that unit, so the one line that turns by the stick turns
//! by the mouse, at any frame rate, in the per-frame tick. Not in the fixed
//! tick: the motion is the frame's, so each fixed tick of a frame turns by
//! the whole frame's push times the fixed step, and a frame with no fixed
//! tick turns by none — read look per frame. Unreal reaches the same place
//! from the other side — a "scale by delta time" modifier on the stick, the
//! mouse left as a distance; Godot, Unity and Bevy leave the two code paths
//! to the game.

use fanalor_render::glam::Vec2;

use super::{Direction, Input};

/// An axis of a motion: the mouse's raw motion, or a finger's drag
/// ([`Binding::TouchDrag`](super::Binding::TouchDrag), which names it
/// alike in a map file rather than a twin enum of two same cases).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum MouseAxis {
    /// Left to right.
    X,
    /// Towards the player to away, or a finger's drag up the screen: up,
    /// as a stick's Y.
    Y,
}

impl Input {
    /// Adds raw motion, in the device's counts, x right and y down as the
    /// platform reports it. Ignored while the window is unfocused, as pads
    /// are; not finite is ignored; ignored while a finger is on the screen,
    /// up to the end of the frame it lifts in — a browser sends a touch's
    /// drag as raw motion too, and a touch stick must not also turn a look
    /// bound to the mouse.
    pub fn on_mouse_motion(&mut self, delta: Vec2) {
        if !self.unfocused && delta.is_finite() && self.touches().is_empty() {
            self.mouse_motion += delta;
        }
    }

    /// The mouse's raw motion summed since the last [`Input::end_frame`]:
    /// the device's counts, x right and y down. Not the cursor's movement
    /// ([`Input::mouse_delta`]): it does not stop at the screen's edge and
    /// keeps coming while the cursor is locked. The units are the device's
    /// — a mouse's counts natively, CSS pixels times the page's scale on the
    /// web — so a game scales them by a sensitivity the player sets.
    pub fn mouse_motion(&self) -> Vec2 {
        self.mouse_motion
    }

    /// How long the frame the motion arrived over is, in seconds: what turns
    /// it into a rate for a binding. The loop sets it each frame before the
    /// actions are derived; until it is above zero a motion binding reads
    /// nothing.
    pub fn set_frame_seconds(&mut self, seconds: f32) {
        self.frame_seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
    }

    /// A `MouseMotion` binding's value: the frame's motion along `axis` and
    /// `direction`, per second, times `scale` — `0` and up, uncapped. Y is
    /// read up, as a stick's. A scale that is not finite and above zero
    /// reads nothing.
    pub(crate) fn motion_value(&self, axis: MouseAxis, direction: Direction, scale: f32) -> f32 {
        if self.frame_seconds <= 0.0 || !scale.is_finite() || scale <= 0.0 {
            return 0.0;
        }
        let along = match axis {
            MouseAxis::X => self.mouse_motion.x,
            MouseAxis::Y => -self.mouse_motion.y,
        };
        direction.part(along / self.frame_seconds * scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{ActionMap, Binding, PadAxis, TouchPhase};

    const LOOK_X: f32 = 0.001;

    fn look(axis: MouseAxis, direction: Direction) -> Binding {
        Binding::MouseMotion {
            axis,
            direction,
            scale: LOOK_X,
        }
    }

    fn map() -> ActionMap {
        let mut map = ActionMap::new();
        map.bind("look_right", look(MouseAxis::X, Direction::Positive));
        map.bind(
            "look_right",
            Binding::PadAxis(PadAxis::RightStickX, Direction::Positive),
        );
        map.bind("look_left", look(MouseAxis::X, Direction::Negative));
        map.bind("look_up", look(MouseAxis::Y, Direction::Positive));
        map
    }

    /// One frame of `seconds` in which the mouse moved `motion`.
    fn frame(input: &mut Input, motion: Vec2, seconds: f32) {
        input.end_frame();
        input.on_mouse_motion(motion);
        input.set_frame_seconds(seconds);
        input.update_actions(&map());
    }

    #[test]
    fn a_motion_reaches_a_bound_action_as_a_rate_scaled() {
        let mut input = Input::new();
        // 10 counts in 1/100 s is 1000 counts a second; times 0.001, one
        // full stick.
        frame(&mut input, Vec2::new(10.0, 0.0), 0.01);
        let right = input.action("look_right");
        assert!(right.is_held() && right.pressed());
        assert!(
            (right.strength() - 1.0).abs() < 1e-6,
            "{}",
            right.strength()
        );
        assert_eq!(input.action("look_left").strength(), 0.0);
        // The same 10 counts over twice the time is half the rate: what a
        // turn multiplied by the frame's seconds needs to move the same.
        frame(&mut input, Vec2::new(10.0, 0.0), 0.02);
        assert!((input.action("look_right").strength() - 0.5).abs() < 1e-6);
        // Still: let go.
        frame(&mut input, Vec2::ZERO, 0.02);
        let right = input.action("look_right");
        assert!(right.released() && right.strength() == 0.0);
    }

    #[test]
    fn a_turn_by_the_rate_covers_the_same_angle_at_any_frame_rate() {
        // 120 counts of mouse in a quarter of a second, cut into frames of
        // 60 Hz and of 144 Hz: the turn summed over the frames is the same.
        let turned = |hertz: u32| {
            let mut input = Input::new();
            let frames = hertz / 4;
            let seconds = 1.0 / hertz as f32;
            (0..frames)
                .map(|_| {
                    frame(&mut input, Vec2::new(120.0 / frames as f32, 0.0), seconds);
                    input.action_axis("look_left", "look_right") * seconds
                })
                .sum::<f32>()
        };
        let (sixty, fast) = (turned(60), turned(144));
        assert!((sixty - 0.12).abs() < 1e-4, "{sixty}");
        assert!((fast - sixty).abs() < 1e-4, "{fast} against {sixty}");
    }

    #[test]
    fn a_flick_is_not_capped_and_a_slow_aim_is_not_dead_zoned() {
        let mut input = Input::new();
        frame(&mut input, Vec2::new(50.0, 0.0), 0.01);
        assert!((input.action("look_right").strength() - 5.0).abs() < 1e-5);
        // 0.1 of a stick: inside the default 0.25 dead zone, still read.
        frame(&mut input, Vec2::new(1.0, 0.0), 0.01);
        assert!((input.action("look_right").strength() - 0.1).abs() < 1e-6);
    }

    #[test]
    fn y_is_read_up_as_a_stick_s() {
        let mut input = Input::new();
        // The platform's y runs down: a mouse pushed away is negative.
        frame(&mut input, Vec2::new(0.0, -10.0), 0.01);
        assert!((input.action("look_up").strength() - 1.0).abs() < 1e-6);
        frame(&mut input, Vec2::new(0.0, 10.0), 0.01);
        assert_eq!(input.action("look_up").strength(), 0.0);
    }

    #[test]
    fn cursor_moves_and_raw_motion_are_counted_apart() {
        let mut input = Input::new();
        // One push of the mouse, as a platform reports it: the cursor moved
        // 40 pixels (accelerated) and the device 10 counts.
        input.on_cursor_moved(Vec2::new(100.0, 100.0));
        input.end_frame();
        input.on_cursor_moved(Vec2::new(140.0, 100.0));
        input.on_mouse_motion(Vec2::new(10.0, 0.0));
        input.set_frame_seconds(0.01);
        input.update_actions(&map());
        assert_eq!(input.mouse_delta(), Vec2::new(40.0, 0.0), "the cursor only");
        assert_eq!(
            input.mouse_motion(),
            Vec2::new(10.0, 0.0),
            "the device only"
        );
        assert!(
            (input.action("look_right").strength() - 1.0).abs() < 1e-6,
            "the binding reads the motion once, not the cursor too: {}",
            input.action("look_right").strength()
        );
        input.end_frame();
        assert_eq!(input.mouse_motion(), Vec2::ZERO, "spent with the frame");
    }

    #[test]
    fn motion_is_ignored_while_unfocused_and_with_no_frame_time() {
        let mut input = Input::new();
        input.on_focus_lost();
        input.on_mouse_motion(Vec2::new(10.0, 0.0));
        assert_eq!(input.mouse_motion(), Vec2::ZERO);
        input.on_focus_gained();
        input.on_mouse_motion(Vec2::new(10.0, f32::NAN));
        assert_eq!(input.mouse_motion(), Vec2::ZERO, "not finite");
        input.on_mouse_motion(Vec2::new(10.0, 0.0));
        input.update_actions(&map());
        assert_eq!(input.action("look_right").strength(), 0.0, "no frame time");
    }

    #[test]
    fn a_finger_s_drag_is_not_the_mouse_s_motion() {
        // A browser sends a touch's drag as raw motion too: a touch stick
        // must not also turn a look bound to the mouse.
        let mut input = Input::new();
        input.on_touch(1, TouchPhase::Started, Vec2::new(200.0, 500.0));
        input.on_touch(1, TouchPhase::Moved, Vec2::new(240.0, 500.0));
        input.on_mouse_motion(Vec2::new(40.0, 0.0));
        assert_eq!(input.mouse_motion(), Vec2::ZERO, "while the finger is down");
        input.on_touch(1, TouchPhase::Ended, Vec2::new(240.0, 500.0));
        input.on_mouse_motion(Vec2::new(5.0, 0.0));
        assert_eq!(input.mouse_motion(), Vec2::ZERO, "nor as it lifts");
        input.end_frame();
        input.on_mouse_motion(Vec2::new(5.0, 0.0));
        assert_eq!(input.mouse_motion(), Vec2::new(5.0, 0.0), "the mouse again");
    }

    #[test]
    fn the_stick_and_the_mouse_drive_one_look_action() {
        let mut input = Input::new();
        input.on_pad_axis(0, PadAxis::RightStickX, 1.0);
        frame(&mut input, Vec2::new(5.0, 0.0), 0.01);
        assert_eq!(
            input.action("look_right").strength(),
            1.0,
            "the stick's full travel over the mouse's half"
        );
    }
}
