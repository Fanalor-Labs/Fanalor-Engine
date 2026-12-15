//! A synced blend's events: its leader's alone — the heaviest clip that
//! has any, so an idle mixed in does not silence a walk.

use super::*;

fn gaits() -> AnimationClips {
    store(&[
        ("idle.anim.ron", clip(2.0, true, &[])),
        (
            "walk.anim.ron",
            clip(1.0, true, &[(0.25, "walk"), (0.75, "walk")]),
        ),
    ])
}

/// `frames` frames of 1/60 s of an idle and a walk at `walk`'s weight.
fn blended(walk: f32, frames: usize) -> Vec<(String, f32)> {
    let mut clips = gaits();
    let mut world = World::new();
    let entity = player(&mut world, "idle.anim.ron");
    playing(&mut world, entity).play_synced(SyncedClips::new([
        (path("idle.anim.ron"), 1.0 - walk),
        (path("walk.anim.ron"), walk),
    ]));
    let mut fired = Vec::new();
    for _ in 0..frames {
        fired.extend(frame(&mut world, &mut clips, 1.0 / 60.0));
    }
    fired
}

#[test]
fn a_slow_walk_mixed_mostly_with_an_idle_still_steps_at_its_share() {
    // 0.8 × 2 + 0.2 × 1 = 1.8 s a cycle: 1080 frames are ten.
    let fired = blended(0.2, 1080);
    assert_eq!(names(&fired), vec!["walk"; 20], "two a cycle");
    assert!(fired.iter().all(|(_, w)| (w - 0.2).abs() < 1e-6));
    assert!(blended(0.0, 1080).is_empty(), "standing: none");
}
