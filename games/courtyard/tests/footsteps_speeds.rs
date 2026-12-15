//! Footsteps between the gaits the clips are drawn at, and off the floor:
//! a slow walk (an idle mixed in, which says nothing) still steps; a speed
//! held where `Walk` and `Run` weigh the same, so the blend tree's leader
//! moves between them, steps steadily, alternating feet; and a fall steps
//! on nothing.

use std::f32::consts::TAU;

#[path = "support/session.rs"]
mod session;

#[path = "support/footsteps.rs"]
mod footsteps;

use footsteps::Yard;

/// The walk speed `yard`'s player is held at, `wobble` either side of
/// `speed` (a sine of 1.7 s), for `frames` frames after `settle` more:
/// the frames heard in, counted from the first after settling, and the
/// feet that stepped, in order.
fn held(
    yard: &mut Yard,
    speed: f32,
    wobble: f32,
    settle: usize,
    frames: usize,
) -> (Vec<usize>, Vec<usize>) {
    assert!(yard.session.press("move_forward"));
    let mut heard = Vec::new();
    let mut feet = Vec::new();
    for n in 0..settle + frames {
        let t = n as f32 * session::FRAME;
        yard.player().walk_speed = speed + wobble * (TAU * t / 1.7).sin();
        let frame = yard.frame();
        if n >= settle {
            heard.extend(std::iter::repeat_n(n - settle, frame.steps.len()));
            feet.extend(frame.footfalls);
        }
    }
    yard.session.release("move_forward");
    (heard, feet)
}

#[test]
fn a_slow_walk_mixed_mostly_with_an_idle_still_steps() {
    let mut yard = Yard::open();
    // 0.5 m/s: a quarter of the walk, three quarters of the idle — a
    // cycle of 0.75 × 2 s + 0.25 × 1 s, a step each 0.875 s.
    let (heard, feet) = held(&mut yard, 0.5, 0.0, 60, 600);
    eprintln!("{} footsteps at 0.5 m/s: {heard:?}", heard.len());
    assert!((10..=13).contains(&heard.len()), "{heard:?}");
    assert!(
        feet.windows(2).all(|w| w[0] != w[1]),
        "alternating: {feet:?}"
    );
}

#[test]
fn a_speed_between_the_walk_and_the_run_steps_steadily_as_the_leader_changes() {
    let mut yard = Yard::open();
    // 3.5 m/s: Walk and Run at a half each, a cycle of 0.8 s; ±0.1 m/s
    // moves the heavier — the leader — from one to the other and back.
    let (heard, feet) = held(&mut yard, 3.5, 0.1, 120, 600);
    let gaps: Vec<usize> = heard.windows(2).map(|w| w[1] - w[0]).collect();
    eprintln!("{} footsteps at 3.5 ± 0.1 m/s, gaps {gaps:?}", heard.len());
    let half = 0.4 / session::FRAME;
    let bad: Vec<&usize> = gaps
        .iter()
        .filter(|&&gap| (gap as f32 - half).abs() > 0.15 * half)
        .collect();
    assert!(heard.len() >= 24, "{heard:?}");
    assert!(
        bad.is_empty(),
        "gaps off a half cycle by more than 15 %: {bad:?} of {gaps:?}"
    );
    assert!(
        feet.windows(2).all(|w| w[0] != w[1]),
        "alternating: {feet:?}"
    );
}

#[test]
fn a_fall_steps_on_nothing_and_a_landing_walks_on() {
    let mut yard = Yard::open();
    assert!(yard.session.press("move_forward"));
    yard.frames(120);
    // Off a ledge: six metres up, still walking forward.
    let world = yard.session.world_mut();
    if let Some(transform) = world.get_mut::<fanalor_scene::Transform3D>(yard.player) {
        transform.translation.y += 6.0;
    }
    let mut airborne = 0;
    let mut in_the_air = 0;
    let mut landed = Vec::new();
    for _ in 0..240 {
        let frame = yard.frame();
        if frame.grounded {
            if airborne > 0 {
                landed.extend(frame.steps);
            }
        } else {
            airborne += 1;
            in_the_air += frame.steps.len() + frame.footfalls.len();
        }
    }
    eprintln!(
        "{airborne} frames off the floor, {in_the_air} steps there, {} after",
        landed.len()
    );
    assert!(airborne >= 50, "a fall of 6 m is over a second: {airborne}");
    assert_eq!(in_the_air, 0, "a fall steps on nothing");
    assert!(!landed.is_empty(), "the walk steps on once it lands");
}
