//! One glTF animation into one clip: each channel a track over its node's
//! entity, glTF's interpolations into the clip's keys.
//!
//! - **`STEP`** keys are [`Ease::Step`] keys and **`LINEAR`** keys
//!   [`Ease::Linear`] ones, value for value: a clip moves between two keys
//!   as glTF does — a line, and a rotation by `slerp` the short way round
//!   (glTF's Appendix C takes the short way too) — so the clip *is* the
//!   channel.
//! - **`CUBICSPLINE`** has tangents, and a clip's keys have none (an ease
//!   is a shape, not a slope). So each segment is cut into equal pieces —
//!   one, then two, four, … up to [`MAX_PIECES`] — until the straight line
//!   between pieces stays within [`CUBIC_TOLERANCE`] of the curve at each
//!   piece's quarter, middle and three-quarter points, and the curve's
//!   value at every cut is keyed linearly. A tolerance rather than a fixed
//!   rate: a rate keys a slow curve far more often than it needs and a
//!   fast one too seldom; this keys each as often as its bend asks.

use std::collections::HashMap;

use fanalor_assets::fanalor_gltf::{Animation, Channel, ChannelTarget, Interpolation, Outline};
use fanalor_render::glam::{Quat, Vec3};

use super::super::clip::AnimationClip;
use super::super::ease::Ease;
use super::super::property::Property;
use super::super::track::{Key, Track};
use super::super::value::Value;
use crate::model::record_path::primitive_name;
use crate::model::{NodeNames, IMPORT_NAME};

/// How far, in the value's own units (metres, a scale, a quaternion's
/// components), a cubic curve made of linear keys may stray from the
/// spline it stands for, for a value of size up to 1 — and that times its
/// size beyond (a float's precision is relative). Checked against half of
/// it at three points a piece, so the promise holds between them: within
/// a short piece the gap between a cubic and its chord is all but a
/// parabola, largest at the middle.
pub const CUBIC_TOLERANCE: f32 = 1e-4;

/// The most pieces one cubic segment is cut into.
pub const MAX_PIECES: usize = 1024;

/// What bounds the keys cutting cubic curves adds to one model's clips:
/// once they hold this many — the file's own keys counted, in the order
/// read — the rest of its cubic segments are keyed at their own keys only,
/// and that is said. The file's own keys are not cut: they are bounded by
/// [`Limits::animation_keys`](fanalor_assets::fanalor_gltf::Limits::animation_keys)
/// when it is read.
pub const MAX_KEYS: usize = 4 << 20;

/// A clip made, and what was left out making it.
#[derive(Debug)]
pub(super) struct Made {
    /// The clip.
    pub clip: AnimationClip,
    /// Channels on a node no path names.
    pub unknown: usize,
    /// Whether [`MAX_KEYS`] cut a cubic curve's pieces short.
    pub capped: bool,
    /// Whether a cubic segment cut into [`MAX_PIECES`] still strayed past
    /// the tolerance.
    pub rough: bool,
}

/// Each node's path from the model's root as a clip names it —
/// `Import/Body/Arm` — or `None` for one a path cannot reach: outside the
/// scene's tree, under one that cannot be reached, named as a sibling is
/// (a path would find the first), or with a `/` in its name. A node is
/// named as its entity is ([`NodeNames`]): without a collision suffix or
/// prefix when `collision_names` reads them, so a clip on `Lift-col` moves
/// the entity `Lift`.
pub(crate) fn node_paths(outline: &Outline, collision_names: bool) -> Vec<Option<String>> {
    let names = NodeNames::of(outline, collision_names).names;
    let mut paths = vec![None; outline.nodes.len()];
    let mut stack: Vec<(Vec<usize>, String, Option<usize>)> =
        vec![(outline.roots.clone(), IMPORT_NAME.to_owned(), None)];
    let mut seen = vec![false; outline.nodes.len()];
    while let Some((children, parent, parent_node)) = stack.pop() {
        let children: Vec<usize> = children
            .into_iter()
            .filter(|&c| c < outline.nodes.len())
            .collect();
        let mut counts: HashMap<String, usize> = mesh_parts(outline, &names, parent_node)
            .into_iter()
            .map(|part| (part, 1))
            .collect();
        for &child in &children {
            *counts.entry(names[child].clone()).or_default() += 1;
        }
        for &child in &children {
            if std::mem::replace(&mut seen[child], true) {
                continue;
            }
            let name = &names[child];
            if counts[name] > 1 || name.contains('/') {
                continue;
            }
            let path = format!("{parent}/{name}");
            stack.push((
                outline.nodes[child].children.clone(),
                path.clone(),
                Some(child),
            ));
            paths[child] = Some(path);
        }
    }
    paths
}

/// The names of the entities a model's prefab puts under `node` for its
/// mesh's primitives past the first — `Cube 1`, `Cube 2`
/// (`model::records`' rule, from the node's entity name in `names`) —
/// which a child node of that name would be confused with.
fn mesh_parts(outline: &Outline, names: &[String], node: Option<usize>) -> Vec<String> {
    let Some((node, name)) = node.and_then(|n| Some((outline.nodes.get(n)?, names.get(n)?))) else {
        return Vec::new();
    };
    let Some(mesh) = node.mesh.and_then(|m| outline.meshes.get(m)) else {
        return Vec::new();
    };
    mesh.primitives
        .iter()
        .skip(1)
        .map(|primitive| primitive_name(name, primitive.index))
        .collect()
}

/// `animation` as a clip over the nodes `paths` names, looping or not,
/// charging the keys it makes to `budget`.
pub(super) fn clip_of(
    animation: &Animation,
    paths: &[Option<String>],
    looping: bool,
    budget: &mut usize,
) -> Made {
    let mut made = Made {
        clip: AnimationClip {
            looping,
            ..AnimationClip::default()
        },
        unknown: 0,
        capped: false,
        rough: false,
    };
    for channel in &animation.channels {
        let Some(Some(target)) = paths.get(channel.node) else {
            made.unknown += 1;
            continue;
        };
        let property = match channel.target {
            ChannelTarget::Translation => Property::Translation3D,
            ChannelTarget::Rotation => Property::Rotation3D,
            ChannelTarget::Scale => Property::Scale3D,
        };
        let mut track = Track::new(target.clone(), property);
        track.keys = match channel.interpolation {
            Interpolation::Step => keys(channel, Ease::Step, budget),
            Interpolation::Linear => keys(channel, Ease::Linear, budget),
            Interpolation::CubicSpline => cubic(channel, budget, &mut made),
        };
        made.clip.tracks.push(track);
    }
    made
}

/// The channel's value at `time` as a key's value.
fn value_at(channel: &Channel, time: f32) -> Value {
    as_value(channel.target, channel.sample(time))
}

fn as_value(target: ChannelTarget, v: [f32; 4]) -> Value {
    match target {
        ChannelTarget::Rotation => Value::Quat(Quat::from_array(v)),
        _ => Value::Vec3(Vec3::new(v[0], v[1], v[2])),
    }
}

/// One key per glTF key, each leaving with `ease`.
fn keys(channel: &Channel, ease: Ease, budget: &mut usize) -> Vec<Key> {
    *budget = budget.saturating_sub(channel.len());
    (0..channel.len())
        .map(|k| {
            Key::new(channel.times[k], as_value(channel.target, channel.value(k))).with_ease(ease)
        })
        .collect()
}

/// Linear keys along a cubic channel: each segment cut into pieces until
/// the line between them stays near the curve (see the module's notes).
fn cubic(channel: &Channel, budget: &mut usize, made: &mut Made) -> Vec<Key> {
    let mut out = Vec::with_capacity(channel.len());
    for k in 0..channel.len() {
        let t0 = channel.times[k];
        out.push(Key::new(t0, value_at(channel, t0)));
        *budget = budget.saturating_sub(1);
        let Some(&t1) = channel.times.get(k + 1) else {
            break;
        };
        let pieces = pieces(channel, t0, t1, budget, made);
        for i in 1..pieces {
            let t = t0 + (t1 - t0) * i as f32 / pieces as f32;
            out.push(Key::new(t, value_at(channel, t)));
        }
        *budget = budget.saturating_sub(pieces - 1);
    }
    out
}

/// How many equal pieces the segment `t0..t1` needs for its chords to stay
/// within half of [`CUBIC_TOLERANCE`] of the curve: at most [`MAX_PIECES`]
/// (`made.rough` then, if that is still too few) and what `budget` allows
/// (`made.capped`).
fn pieces(channel: &Channel, t0: f32, t1: f32, budget: &usize, made: &mut Made) -> usize {
    let span = t1 - t0;
    if span <= 0.0 {
        return 1;
    }
    let mut n = 1;
    loop {
        let close = (0..n).all(|i| {
            let a = t0 + span * i as f32 / n as f32;
            let b = t0 + span * (i + 1) as f32 / n as f32;
            let (va, vb) = (value_at(channel, a), value_at(channel, b));
            [0.25, 0.5, 0.75].into_iter().all(|s| {
                let chord = va.lerp(vb, s);
                let curve = value_at(channel, a + (b - a) * s);
                within(chord, curve, CUBIC_TOLERANCE / 2.0)
            })
        });
        if close {
            return n;
        }
        if n >= MAX_PIECES {
            made.rough = true;
            return n;
        }
        if n * 2 > *budget {
            made.capped = true;
            return n;
        }
        n *= 2;
    }
}

/// Whether two values of one kind are within `tolerance` of each other,
/// scaled by their size past 1. Two rotations are compared on one side
/// (`q` and `-q` are one rotation).
fn within(a: Value, b: Value, tolerance: f32) -> bool {
    let (a, b) = match (a, b) {
        (Value::Vec3(a), Value::Vec3(b)) => (a.extend(0.0).to_array(), b.extend(0.0).to_array()),
        (Value::Quat(a), Value::Quat(b)) => {
            let b = if a.dot(b) < 0.0 { -b } else { b };
            (a.to_array(), b.to_array())
        }
        _ => return a == b,
    };
    let size = a.iter().chain(&b).fold(1.0f32, |m, v| m.max(v.abs()));
    a.iter()
        .zip(&b)
        .all(|(x, y)| (x - y).abs() <= tolerance * size)
}
