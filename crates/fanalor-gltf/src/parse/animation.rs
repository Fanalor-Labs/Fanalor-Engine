//! A file's animations: each channel's keys read out of its sampler's
//! accessors, every range checked.

use gltf::accessor::{DataType, Dimensions};
use gltf::animation::{Interpolation as GltfInterpolation, Property};
use gltf::Document;

use crate::accessor::read_floats;
use crate::budget::Budget;
use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::{Animation, Channel, ChannelTarget, Interpolation};

/// What a channel can be left out for, said once each with a count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Skipped {
    /// A target this engine does not read — a `path` `gltf-json` does not
    /// know (`KHR_animation_pointer`'s `"pointer"`, a typo), or an
    /// interpolation it does not.
    UnknownTarget,
    /// Morph target weights: morph targets are not drawn.
    MorphWeights,
    /// Times and values that do not pair up: a cubic channel without three
    /// values a key, or a count that differs.
    Mismatched,
    /// Times that are not finite, or go back, or repeat (glTF's times
    /// strictly increase).
    BadTimes,
    /// Values that are not finite: a NaN or an infinity in a key.
    NotFinite,
    /// A target node, or a sampler, the file does not have. Neither is
    /// checked by `gltf-json`'s validation for a channel's target, and
    /// `gltf`'s `Target::node` unwraps the lookup — so such a channel is
    /// taken out of the JSON before anything reads it.
    NoSuchIndex,
}

impl Skipped {
    pub(crate) fn describe(self) -> &'static str {
        match self {
            Self::UnknownTarget => {
                "animation channels with a target or interpolation this engine does not read \
                 are left out"
            }
            Self::MorphWeights => {
                "animation channels on morph target weights are left out: morph targets are \
                 not drawn"
            }
            Self::Mismatched => {
                "animation channels whose times and values do not pair up are left out"
            }
            Self::BadTimes => {
                "animation channels whose times are not finite, go back or repeat are left out"
            }
            Self::NotFinite => "animation channels whose values are not finite are left out",
            Self::NoSuchIndex => {
                "animation channels on no such node, or with no such sampler, are left out"
            }
        }
    }
}

/// Every animation, its channels read; what was left out counted into
/// `skipped`. Refused — the whole file — for an accessor that cannot be
/// read, or keys past [`Limits::animation_keys`].
pub(super) fn read_all(
    document: &Document,
    buffers: &[Vec<u8>],
    limits: &Limits,
    budget: &mut Budget,
    skipped: &mut Vec<Skipped>,
) -> Result<Vec<Animation>, GltfError> {
    let mut animations = Vec::with_capacity(document.animations().len());
    for animation in document.animations() {
        let mut channels = Vec::new();
        for channel in animation.channels() {
            let target = match channel.target().property() {
                Property::Translation => ChannelTarget::Translation,
                Property::Rotation => ChannelTarget::Rotation,
                Property::Scale => ChannelTarget::Scale,
                Property::MorphTargetWeights => {
                    skipped.push(Skipped::MorphWeights);
                    continue;
                }
            };
            let sampler = channel.sampler();
            let interpolation = match sampler.interpolation() {
                GltfInterpolation::Step => Interpolation::Step,
                GltfInterpolation::Linear => Interpolation::Linear,
                GltfInterpolation::CubicSpline => Interpolation::CubicSpline,
            };
            let input = sampler.input();
            let output = sampler.output();
            budget
                .animation_keys
                .take(input.count().saturating_add(output.count()))?;
            if input.dimensions() != Dimensions::Scalar || input.data_type() != DataType::F32 {
                return Err(GltfError::Accessor {
                    accessor: input.index(),
                    reason: format!(
                        "an animation's times must be SCALAR floats, not {:?} {:?}",
                        input.dimensions(),
                        input.data_type()
                    ),
                });
            }
            let times: Vec<f32> = read_floats::<1>(&input, buffers, limits)?
                .into_iter()
                .map(|[t]| t)
                .collect();
            let values: Vec<[f32; 4]> = match target {
                ChannelTarget::Rotation => read_floats::<4>(&output, buffers, limits)?,
                _ => read_floats::<3>(&output, buffers, limits)?
                    .into_iter()
                    .map(|[x, y, z]| [x, y, z, 0.0])
                    .collect(),
            };
            let per_key = if interpolation == Interpolation::CubicSpline {
                3
            } else {
                1
            };
            if times.is_empty() || Some(values.len()) != times.len().checked_mul(per_key) {
                skipped.push(Skipped::Mismatched);
                continue;
            }
            let increasing = times.windows(2).all(|w| w[0] < w[1]);
            if !increasing || times.iter().any(|t| !t.is_finite()) {
                skipped.push(Skipped::BadTimes);
                continue;
            }
            if values.iter().flatten().any(|v| !v.is_finite()) {
                skipped.push(Skipped::NotFinite);
                continue;
            }
            channels.push(Channel {
                // In range: `strip_channels` took out every channel whose
                // node the file has not, before the document was made.
                node: channel.target().node().index(),
                target,
                interpolation,
                times,
                values,
            });
        }
        animations.push(Animation {
            name: animation.name().map(str::to_owned),
            channels,
        });
    }
    Ok(animations)
}

/// Takes out of `root`, before the document is made, every channel no
/// reader may touch, and answers what it took:
///
/// - a target node or a sampler the file does not have
///   ([`Skipped::NoSuchIndex`]): `gltf-json` never validates a channel's
///   target, and `gltf`'s `Target::node` unwraps it — a stray index would
///   panic the reader, not refuse the file;
/// - a target path or sampler interpolation `gltf-json` read as invalid
///   ([`Skipped::UnknownTarget`]): validation would refuse the whole file,
///   meshes and all, for one channel this engine does not read. A sampler
///   left with an invalid interpolation is then named by no channel, and is
///   made `STEP` so validation passes it.
pub(super) fn strip_channels(root: &mut gltf::json::Root) -> Vec<Skipped> {
    use gltf::json::validation::Checked;
    let mut stripped = Vec::new();
    let nodes = root.nodes.len();
    for animation in &mut root.animations {
        let samplers = &animation.samplers;
        animation.channels.retain(|channel| {
            let Some(sampler) = samplers.get(channel.sampler.value()) else {
                stripped.push(Skipped::NoSuchIndex);
                return false;
            };
            if channel.target.node.value() >= nodes {
                stripped.push(Skipped::NoSuchIndex);
                return false;
            }
            let known_path = matches!(channel.target.path, Checked::Valid(_));
            let known_interpolation = matches!(sampler.interpolation, Checked::Valid(_));
            if !(known_path && known_interpolation) {
                stripped.push(Skipped::UnknownTarget);
                return false;
            }
            true
        });
        for sampler in &mut animation.samplers {
            if matches!(sampler.interpolation, Checked::Invalid) {
                sampler.interpolation = Checked::Valid(GltfInterpolation::Step);
            }
        }
    }
    stripped
}
