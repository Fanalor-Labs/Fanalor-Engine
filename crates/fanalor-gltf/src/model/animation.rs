//! A model's animations: keyframes per channel, sampled as glTF says.

/// One glTF animation: channels that move nodes together, on one clock.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Animation {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// The channels read, in the file's order. A channel that could not be
    /// read is left out and said in [`AnimationFile::warnings`].
    pub channels: Vec<Channel>,
}

/// One channel: one property of one node, keyed over time.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    /// The node it moves, an index into the file's nodes.
    pub node: usize,
    /// Which of the node's properties.
    pub target: ChannelTarget,
    /// How the value moves between keys.
    pub interpolation: Interpolation,
    /// Seconds, increasing, at least one.
    pub times: Vec<f32>,
    /// The values: one per time, or — for
    /// [`CubicSpline`](Interpolation::CubicSpline) — three per time, the
    /// in-tangent, the value and the out-tangent. A translation or a scale
    /// fills the first three components and leaves the fourth 0; a
    /// rotation is `[x, y, z, w]`.
    pub values: Vec<[f32; 4]>,
}

/// The node property a channel moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelTarget {
    /// Its translation, metres.
    Translation,
    /// Its rotation, a quaternion `[x, y, z, w]`.
    Rotation,
    /// Its scale.
    Scale,
}

/// glTF's three interpolations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Interpolation {
    /// Each key held until the next.
    Step,
    /// A straight line between keys; a rotation by `slerp`, the short way.
    Linear,
    /// A cubic Hermite spline through the keys with the file's tangents.
    CubicSpline,
}

/// What [`animations`](crate::animations) reads of a file: its node tree
/// (to name each channel's node by its path) and its animations.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimationFile {
    /// The file's outline: nodes, roots, names.
    pub outline: crate::Outline,
    /// The animations, in the file's order — an index is the file's.
    pub animations: Vec<Animation>,
    /// What was left out, one line per kind with how often — a channel on
    /// morph target weights, one whose target this engine cannot read.
    pub warnings: Vec<String>,
}

impl Channel {
    /// How many keys it has: its times.
    pub fn len(&self) -> usize {
        self.times.len()
    }

    /// Whether it has no keys. A channel read from a file always has one.
    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }

    /// The value of key `k`: the spline vertex of a cubic one.
    pub fn value(&self, k: usize) -> [f32; 4] {
        match self.interpolation {
            Interpolation::CubicSpline => self.values[3 * k + 1],
            _ => self.values[k],
        }
    }

    /// Its value at `time`, as glTF 2.0's Appendix C says: before the first
    /// key its value, after the last the last's; between two keys held
    /// (`STEP`), along a line (`LINEAR`; a rotation by `slerp` the short
    /// way round) or along the Hermite spline with the tangents scaled by
    /// the keys' spacing (`CUBICSPLINE`; a rotation normalised after).
    ///
    /// The reference the engine's imported clips are measured against.
    /// `[0; 4]` for a channel with no keys.
    pub fn sample(&self, time: f32) -> [f32; 4] {
        let Some(&first) = self.times.first() else {
            return [0.0; 4];
        };
        if time.is_nan() || time <= first {
            return self.value(0);
        }
        let next = self.times.partition_point(|&t| t <= time);
        if next >= self.times.len() {
            return self.value(self.times.len() - 1);
        }
        let k = next - 1;
        let (t0, t1) = (self.times[k], self.times[next]);
        let span = t1 - t0;
        let s = if span > 0.0 { (time - t0) / span } else { 0.0 };
        let rotation = self.target == ChannelTarget::Rotation;
        match self.interpolation {
            Interpolation::Step => self.value(k),
            Interpolation::Linear if rotation => slerp(self.value(k), self.value(next), s),
            Interpolation::Linear => lerp(self.value(k), self.value(next), s),
            Interpolation::CubicSpline => {
                let p0 = self.values[3 * k + 1];
                let m0 = self.values[3 * k + 2];
                let m1 = self.values[3 * next];
                let p1 = self.values[3 * next + 1];
                let (s2, s3) = (s * s, s * s * s);
                let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
                let h10 = s3 - 2.0 * s2 + s;
                let h01 = -2.0 * s3 + 3.0 * s2;
                let h11 = s3 - s2;
                let v = std::array::from_fn(|c| {
                    h00 * p0[c] + h10 * span * m0[c] + h01 * p1[c] + h11 * span * m1[c]
                });
                if rotation {
                    normalized(v)
                } else {
                    v
                }
            }
        }
    }
}

fn lerp(a: [f32; 4], b: [f32; 4], s: f32) -> [f32; 4] {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * s)
}

/// glTF's `slerp` (Appendix C), the short way: the far end negated when
/// the two are more than half a turn apart, a line when nearly equal.
fn slerp(a: [f32; 4], mut b: [f32; 4], s: f32) -> [f32; 4] {
    let mut dot: f32 = (0..4).map(|c| a[c] * b[c]).sum();
    if dot < 0.0 {
        b = b.map(|v| -v);
        dot = -dot;
    }
    if dot > 0.9995 {
        return normalized(lerp(a, b, s));
    }
    let angle = dot.clamp(-1.0, 1.0).acos();
    let sin = angle.sin();
    let (wa, wb) = (((1.0 - s) * angle).sin() / sin, (s * angle).sin() / sin);
    std::array::from_fn(|c| wa * a[c] + wb * b[c])
}

fn normalized(v: [f32; 4]) -> [f32; 4] {
    let length = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if length > 0.0 && length.is_finite() {
        v.map(|c| c / length)
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(
        target: ChannelTarget,
        interpolation: Interpolation,
        values: &[[f32; 4]],
    ) -> Channel {
        let keys = match interpolation {
            Interpolation::CubicSpline => values.len() / 3,
            _ => values.len(),
        };
        Channel {
            node: 0,
            target,
            interpolation,
            times: (0..keys).map(|k| k as f32).collect(),
            values: values.to_vec(),
        }
    }

    #[test]
    fn step_holds_and_linear_moves_between_keys() {
        let values = [[0.0, 0.0, 0.0, 0.0], [2.0, 4.0, -6.0, 0.0]];
        let step = channel(ChannelTarget::Translation, Interpolation::Step, &values);
        assert_eq!(step.sample(0.99), values[0]);
        assert_eq!(step.sample(1.0), values[1]);
        let line = channel(ChannelTarget::Translation, Interpolation::Linear, &values);
        assert_eq!(line.sample(0.5), [1.0, 2.0, -3.0, 0.0]);
        assert_eq!(line.sample(-1.0), values[0], "held before");
        assert_eq!(line.sample(9.0), values[1], "held after");
        assert_eq!(line.sample(f32::NAN), values[0]);
    }

    #[test]
    fn a_rotation_turns_the_short_way() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        // 0° and 270° about Y: the short way is −90°, through −45°.
        let values = [[0.0, 0.0, 0.0, 1.0], [0.0, half, 0.0, -half]];
        let turn = channel(ChannelTarget::Rotation, Interpolation::Linear, &values);
        let q = turn.sample(0.5);
        let expected = [
            0.0,
            -(22.5f32.to_radians().sin()),
            0.0,
            22.5f32.to_radians().cos(),
        ];
        for c in 0..4 {
            assert!((q[c] - expected[c]).abs() < 1e-6, "{q:?}");
        }
    }

    #[test]
    fn a_cubic_spline_passes_its_keys_and_follows_its_tangents() {
        // 0 → 1 over a second, leaving with slope 3 and arriving with 0.
        let values = [
            [0.0; 4],
            [0.0, 0.0, 0.0, 0.0],
            [3.0, 0.0, 0.0, 0.0],
            [0.0; 4],
            [1.0, 0.0, 0.0, 0.0],
            [0.0; 4],
        ];
        let cubic = channel(
            ChannelTarget::Translation,
            Interpolation::CubicSpline,
            &values,
        );
        assert_eq!(cubic.sample(0.0)[0], 0.0);
        assert_eq!(cubic.sample(1.0)[0], 1.0);
        // h00·0 + h10·3 + h01·1 + h11·0 at s = 0.5: 0.375 + 0.5.
        assert!((cubic.sample(0.5)[0] - 0.875).abs() < 1e-6);
        assert_eq!(cubic.value(1), [1.0, 0.0, 0.0, 0.0]);
    }
}
