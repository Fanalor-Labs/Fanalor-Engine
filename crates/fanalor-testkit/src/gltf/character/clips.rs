//! The character's three clips: every joint's turn at each key, and the
//! clip written into the document.

use super::super::GltfBuilder;
use super::{CHARACTER_WALK_SECONDS, RUN_SECONDS};
use super::{IDLE_SECONDS, JOINTS};
use crate::synth::sine;

/// A turn of one joint in a clip: about which axis, and by how many
/// degrees at each of the clip's keys.
type Track = (usize, Axis, &'static [f64]);

/// The axis a joint turns about. A limb hanging down swings back for a
/// positive turn about X (and forward for a negative one); a left arm
/// lifts outward for a positive turn about Z.
#[derive(Clone, Copy)]
enum Axis {
    X,
    Z,
}

/// A clip: its name, key times, the hips' height at each key, and every
/// joint's turn — all eleven, in every clip, so a blend between any two
/// never leaves a joint where a third put it. The first and last keys are
/// equal: each loops without a seam.
pub(super) struct ClipSpec {
    name: &'static str,
    times: &'static [f32],
    hips_height: &'static [f32],
    tracks: [Track; 11],
}

pub(super) const CLIPS: [ClipSpec; 3] = [
    ClipSpec {
        name: "Idle",
        times: &[0.0, 1.0, IDLE_SECONDS],
        hips_height: &[0.95, 0.94, 0.95],
        tracks: [
            (0, Axis::X, &[0.0, 0.0, 0.0]),
            (1, Axis::X, &[0.0, 2.0, 0.0]),
            (2, Axis::X, &[0.0, -1.5, 0.0]),
            (3, Axis::Z, &[5.0, 7.0, 5.0]),
            (4, Axis::X, &[-8.0, -10.0, -8.0]),
            (5, Axis::Z, &[-5.0, -7.0, -5.0]),
            (6, Axis::X, &[-8.0, -10.0, -8.0]),
            (7, Axis::X, &[0.0, -1.5, 0.0]),
            (8, Axis::X, &[0.0, 3.0, 0.0]),
            (9, Axis::X, &[0.0, -1.5, 0.0]),
            (10, Axis::X, &[0.0, 3.0, 0.0]),
        ],
    },
    ClipSpec {
        name: "Walk",
        times: &[0.0, 0.25, 0.5, 0.75, CHARACTER_WALK_SECONDS],
        hips_height: &[0.93, 0.95, 0.93, 0.95, 0.93],
        tracks: [
            (0, Axis::X, &[0.0, 0.0, 0.0, 0.0, 0.0]),
            (1, Axis::X, &[3.0, 3.0, 3.0, 3.0, 3.0]),
            (2, Axis::X, &[-3.0, -3.0, -3.0, -3.0, -3.0]),
            (3, Axis::X, &[20.0, 0.0, -20.0, 0.0, 20.0]),
            (4, Axis::X, &[-15.0, -15.0, -15.0, -15.0, -15.0]),
            (5, Axis::X, &[-20.0, 0.0, 20.0, 0.0, -20.0]),
            (6, Axis::X, &[-15.0, -15.0, -15.0, -15.0, -15.0]),
            (7, Axis::X, &[-25.0, 0.0, 25.0, 0.0, -25.0]),
            (8, Axis::X, &[5.0, 5.0, 10.0, 40.0, 5.0]),
            (9, Axis::X, &[25.0, 0.0, -25.0, 0.0, 25.0]),
            (10, Axis::X, &[10.0, 40.0, 5.0, 5.0, 10.0]),
        ],
    },
    ClipSpec {
        name: "Run",
        times: &[0.0, 0.15, 0.3, 0.45, RUN_SECONDS],
        hips_height: &[0.9, 0.94, 0.9, 0.94, 0.9],
        tracks: [
            (0, Axis::X, &[0.0, 0.0, 0.0, 0.0, 0.0]),
            (1, Axis::X, &[12.0, 12.0, 12.0, 12.0, 12.0]),
            (2, Axis::X, &[-8.0, -8.0, -8.0, -8.0, -8.0]),
            (3, Axis::X, &[45.0, 0.0, -45.0, 0.0, 45.0]),
            (4, Axis::X, &[-80.0, -80.0, -80.0, -80.0, -80.0]),
            (5, Axis::X, &[-45.0, 0.0, 45.0, 0.0, -45.0]),
            (6, Axis::X, &[-80.0, -80.0, -80.0, -80.0, -80.0]),
            (7, Axis::X, &[-50.0, 0.0, 40.0, 0.0, -50.0]),
            (8, Axis::X, &[25.0, 30.0, 40.0, 100.0, 25.0]),
            (9, Axis::X, &[40.0, 0.0, -50.0, 0.0, 40.0]),
            (10, Axis::X, &[40.0, 100.0, 25.0, 30.0, 40.0]),
        ],
    },
];

impl GltfBuilder {
    /// One clip: a sampler per joint's rotation and one for the hips'
    /// translation, all on the clip's one set of key times.
    pub(super) fn add_clip(&mut self, clip: &ClipSpec, joints: &[usize]) -> usize {
        let times = self.add_scalars(clip.times);
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        for &(joint, axis, degrees) in &clip.tracks {
            let turns: Vec<[f32; 4]> = degrees.iter().map(|&d| turn(axis, d)).collect();
            let values = self.add_vec4(&turns);
            channels.push(format!(
                r#"{{"sampler":{},"target":{{"node":{},"path":"rotation"}}}}"#,
                samplers.len(),
                joints[joint]
            ));
            samplers.push(format!(r#"{{"input":{times},"output":{values}}}"#));
        }
        let [x, _, z] = JOINTS[0].2;
        let heights: Vec<[f32; 3]> = clip.hips_height.iter().map(|&y| [x, y, z]).collect();
        let values = self.add_vec3(&heights);
        channels.push(format!(
            r#"{{"sampler":{},"target":{{"node":{},"path":"translation"}}}}"#,
            samplers.len(),
            joints[0]
        ));
        samplers.push(format!(r#"{{"input":{times},"output":{values}}}"#));
        self.add_animation_json(format!(
            r#"{{"name":"{}","samplers":[{}],"channels":[{}]}}"#,
            clip.name,
            samplers.join(","),
            channels.join(",")
        ))
    }
}

/// A turn of `degrees` about `axis` as a unit quaternion `[x, y, z, w]`,
/// by [`sine`]'s polynomial so the file is the same on every platform.
fn turn(axis: Axis, degrees: f64) -> [f32; 4] {
    let half = degrees / 720.0; // half the angle, in turns
    let (s, c) = (sine(half) as f32, sine(half + 0.25) as f32);
    match axis {
        Axis::X => [s, 0.0, 0.0, c],
        Axis::Z => [0.0, 0.0, s, c],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clip_keys_every_joint_and_loops() {
        for clip in &CLIPS {
            let keys = clip.times.len();
            assert_eq!(clip.hips_height.len(), keys, "{}", clip.name);
            assert_eq!(clip.hips_height[0], clip.hips_height[keys - 1]);
            let mut seen: Vec<usize> = clip.tracks.iter().map(|t| t.0).collect();
            seen.sort_unstable();
            assert_eq!(seen, (0..JOINTS.len()).collect::<Vec<_>>(), "{}", clip.name);
            for (joint, _, degrees) in &clip.tracks {
                assert_eq!(degrees.len(), keys, "{} joint {joint}", clip.name);
                assert_eq!(degrees[0], degrees[keys - 1], "{} joint {joint}", clip.name);
            }
        }
    }

    #[test]
    fn a_turn_is_a_unit_quaternion() {
        let q = turn(Axis::X, 90.0);
        let h = std::f32::consts::FRAC_PI_4;
        assert!((q[0] - h.sin()).abs() < 1e-6 && (q[3] - h.cos()).abs() < 1e-6);
        let q = turn(Axis::Z, -45.0);
        let length: f32 = q.iter().map(|c| c * c).sum();
        assert!((length - 1.0).abs() < 1e-6);
    }
}
