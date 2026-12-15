//! Where each foot steps in `Walk` and `Run`: mid-stance, the key at which
//! its thigh passes upright moving back — the leg straight under the
//! hips, its foot planted — and the footfall event the import settings put
//! there: a sound at the foot's shin, which the engine plays as the clip
//! passes it.
//!
//! Not where the sole is lowest: the two clips are synced by phase, and a
//! blend tree's leader moves from one to the other as the speed does, so a
//! foot's step must be at the same phase in both or the change would step
//! twice or not at all. Both clips key their thighs at the same phases
//! (upright at a quarter and three quarters of the cycle), so mid-stance
//! is; the lowest point is not (the walk's swinging toe brushes the floor,
//! as low as its planted heel).

use fanalor_assets::{AssetPath, ClipEvent, ClipSound};

use super::clips::{Axis, ClipSpec};
use super::{bind_positions, BLOCKS, JOINTS};

/// The shins whose blocks are the feet, left then right: indices into
/// [`JOINTS`], and the event's argument.
const FEET: [(usize, &str); 2] = [(8, "left"), (10, "right")];

/// How finely a cycle is searched for a foot's lowest point: steps a
/// second.
const SEARCH: f32 = 1000.0;

/// The footfall `clip`'s feet make: one event per foot at mid-stance
/// ([`planted`]), each playing the footstep at that foot's shin, as the player's
/// `Feet` source did before clips had events (volume 0.6 over 15 m, on
/// the `sfx` bus).
pub(super) fn footfalls(clip: &ClipSpec) -> Vec<ClipEvent> {
    let mut events: Vec<ClipEvent> = FEET
        .iter()
        .map(|&(shin, side)| ClipEvent {
            time: planted(clip, shin),
            name: "footfall".to_owned(),
            arg: side.to_owned(),
            sound: Some(ClipSound {
                clip: Some(AssetPath::new("sounds/footstep.wav").expect("a valid path")),
                volume: 0.6,
                range: 15.0,
                bus: "sfx".to_owned(),
            }),
            target: path_of(shin),
            ..ClipEvent::default()
        })
        .collect();
    events.sort_by(|a, b| a.time.total_cmp(&b.time));
    events
}

/// The path a clip names joint `j` by, from the model's instance root:
/// the import record over the file's top nodes, then the joints' names.
pub(super) fn path_of(j: usize) -> String {
    let mut names = vec![JOINTS[j].0];
    let mut at = j;
    while let Some(parent) = JOINTS[at].1 {
        names.push(JOINTS[parent].0);
        at = parent;
    }
    names.push("Import");
    names.reverse();
    names.join("/")
}

/// The key time in `clip`'s cycle at which `shin`'s thigh passes upright
/// moving back — swung forward at the key before, back at the key after:
/// the foot planted under the hips.
pub(super) fn planted(clip: &ClipSpec, shin: usize) -> f32 {
    let thigh = JOINTS[shin].1.expect("a shin hangs from its thigh");
    let (_, _, degrees) = clip
        .tracks
        .iter()
        .find(|track| track.0 == thigh)
        .expect("every joint is keyed");
    (1..degrees.len() - 1)
        .find(|&k| degrees[k] == 0.0 && degrees[k - 1] < 0.0 && degrees[k + 1] > 0.0)
        .map(|k| clip.times[k])
        .expect("a stride keys its thigh upright moving back")
}

/// The time in `clip`'s cycle, on [`SEARCH`]'s grid, at which the foot of
/// `shin` is lowest — the first, should two be.
pub(super) fn lowest(clip: &ClipSpec, shin: usize) -> f32 {
    let length = *clip.times.last().expect("keys");
    let steps = (length * SEARCH).round() as usize;
    let mut best = (f32::INFINITY, 0.0);
    for i in 0..steps {
        let time = i as f32 / SEARCH;
        let height = sole(clip, shin, time);
        if height < best.0 - 1e-7 {
            best = (height, time);
        }
    }
    best.1
}

/// How high the lowest corner of `shin`'s foot block is at `time`, in the
/// character's space: the hips at their keyed height, each joint of the
/// chain turned about X by its keyed angle (glTF's linear rotation between
/// two turns about one axis is the angle's lerp).
pub(super) fn sole(clip: &ClipSpec, shin: usize, time: f32) -> f32 {
    let mut chain = vec![shin];
    while let Some(parent) = JOINTS[*chain.last().expect("one")].1 {
        chain.push(parent);
    }
    chain.reverse();
    let bind = bind_positions();
    // (y, z) of each joint, and the turn accumulated down to it.
    let mut place = [lerp(clip.times, clip.hips_height, time), 0.0];
    let mut turn = 0.0;
    for (n, &joint) in chain.iter().enumerate() {
        if n > 0 {
            let [_, y, z] = JOINTS[joint].2;
            let [dy, dz] = rotate([y, z], turn);
            place = [place[0] + dy, place[1] + dz];
        }
        turn += angle(clip, joint, time);
    }
    let (low, high, _, _) = BLOCKS
        .iter()
        .find(|block| block.2 == shin && block.0[1] == 0.0)
        .expect("a foot block on the shin");
    let mut lowest = f32::INFINITY;
    for y in [low[1], high[1]] {
        for z in [low[2], high[2]] {
            let corner = [y - bind[shin][1], z - bind[shin][2]];
            lowest = lowest.min(place[0] + rotate(corner, turn)[0]);
        }
    }
    lowest
}

/// `joint`'s turn about X in `clip` at `time`, radians.
fn angle(clip: &ClipSpec, joint: usize, time: f32) -> f32 {
    let (_, axis, degrees) = clip
        .tracks
        .iter()
        .find(|track| track.0 == joint)
        .expect("every joint is keyed");
    assert!(*axis == Axis::X, "a leg turns about X");
    let degrees: Vec<f32> = degrees.iter().map(|&d| d as f32).collect();
    lerp(clip.times, &degrees, time).to_radians()
}

/// `(y, z)` turned by `angle` about X: +Y towards +Z.
fn rotate([y, z]: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [y * c - z * s, y * s + z * c]
}

/// `values` keyed at `times`, linearly between them, at `time`.
fn lerp(times: &[f32], values: &[f32], time: f32) -> f32 {
    let next = times.iter().position(|&t| t > time).unwrap_or(times.len());
    if next == 0 {
        return values[0];
    }
    if next == times.len() {
        return values[times.len() - 1];
    }
    let (t0, t1) = (times[next - 1], times[next]);
    let share = (time - t0) / (t1 - t0);
    values[next - 1] + (values[next] - values[next - 1]) * share
}

#[cfg(test)]
mod tests {
    use super::super::clips::CLIPS;
    use super::*;

    #[test]
    fn each_foot_steps_half_a_cycle_from_the_other_planted_at_one_phase_in_both_gaits() {
        let gaits: Vec<&ClipSpec> = CLIPS.iter().filter(|c| c.name != "Idle").collect();
        let mut phases = Vec::new();
        for clip in &gaits {
            let length = *clip.times.last().expect("keys");
            let [left, right] = [planted(clip, 8), planted(clip, 10)];
            let apart = (right - left).rem_euclid(length);
            assert!(
                (apart - length / 2.0).abs() < 1e-6,
                "{}: left {left}, right {right}",
                clip.name
            );
            for (shin, other) in [(8, 10), (10, 8)] {
                let at = planted(clip, shin);
                let height = sole(clip, shin, at);
                let floor = sole(clip, shin, lowest(clip, shin));
                // Planted: the lower foot, within 2 cm of its lowest.
                assert!(height < sole(clip, other, at), "{} {shin}", clip.name);
                assert!(
                    height - floor < 0.02,
                    "{} {shin}: {height} over {floor}",
                    clip.name
                );
            }
            phases.push([left / length, right / length]);
        }
        for foot in 0..2 {
            let (walk, run) = (phases[0][foot], phases[1][foot]);
            assert!(
                (walk - run).abs() < 1e-6,
                "the same phase in both: {walk}, {run}"
            );
        }
    }

    #[test]
    fn a_shin_is_named_from_the_import_record_down() {
        assert_eq!(path_of(8), "Import/Hips/ThighL/ShinL");
        assert_eq!(path_of(10), "Import/Hips/ThighR/ShinR");
    }
}
