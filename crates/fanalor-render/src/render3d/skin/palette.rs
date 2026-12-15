//! One skin's joint matrices for a frame, as its uniform block holds them.

use std::fmt;

use glam::{Affine3A, Mat3A, Vec3A};

/// The most joints a skin's palette holds: 256 affine 3×4 matrices, 12 KiB
/// — inside WebGL2's 16 KiB uniform block, the floor
/// (docs/decisions/3d-overview.md, "WebGL2 is the floor").
pub const MAX_JOINTS: usize = 256;

/// The palette's uniform block, bytes: [`MAX_JOINTS`] matrices of three
/// `vec4`s — what one skin's binding window spans.
pub const PALETTE_BYTES: u64 = (MAX_JOINTS * 48) as u64;

/// Why a skin cannot be posed on the GPU.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it
/// outside this crate keeps a `_` arm. One naming every variant does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_render::render3d::SkinRefused as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::TooManyJoints { .. } => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkinRefused {
    /// It names more joints than a palette holds.
    TooManyJoints {
        /// How many it names.
        joints: usize,
    },
}

impl fmt::Display for SkinRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyJoints { joints } => write!(
                f,
                "{joints} joints is more than a skin's palette holds ({MAX_JOINTS}: 3×4 matrices \
                 in one uniform block, within WebGL2's 16 KiB); split the mesh by the joints \
                 it uses"
            ),
        }
    }
}

impl std::error::Error for SkinRefused {}

/// One skin's joint matrices this frame: each takes a vertex from the
/// mesh's bind pose, in the mesh's own space, to where its joint carries
/// it — still in the mesh's space, so the instance's model matrix places
/// it after. The identity holds a vertex where the mesh is.
///
/// Stored as the GPU reads it: an affine 3×4's rows, the translation in
/// `w` — the instance's layout.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JointPalette3D {
    rows: Vec<[[f32; 4]; 3]>,
}

impl JointPalette3D {
    /// The palette of `matrices`, one per joint in the skin's order;
    /// refused past [`MAX_JOINTS`]. A matrix that is not finite is the
    /// identity: its vertices stay with the mesh rather than leave the
    /// picture (the caller says why).
    pub fn new(matrices: &[Affine3A]) -> Result<Self, SkinRefused> {
        let mut palette = Self::default();
        palette.fill(matrices.iter().copied())?;
        Ok(palette)
    }

    /// Refills it with `matrices`, as [`new`](Self::new) makes one, in the
    /// storage it already has: a palette posed every frame allocates once.
    /// Past [`MAX_JOINTS`] it is refused and left empty.
    pub fn fill(
        &mut self,
        matrices: impl IntoIterator<Item = Affine3A>,
    ) -> Result<(), SkinRefused> {
        self.rows.clear();
        let mut matrices = matrices.into_iter();
        for m in matrices.by_ref() {
            if self.rows.len() == MAX_JOINTS {
                self.rows.clear();
                return Err(SkinRefused::TooManyJoints {
                    joints: MAX_JOINTS + 1 + matrices.count(),
                });
            }
            self.rows.push(rows(&m));
        }
        Ok(())
    }

    /// `joints` identities: every vertex held where the mesh is.
    pub fn identity(joints: usize) -> Result<Self, SkinRefused> {
        Self::new(&vec![Affine3A::IDENTITY; joints])
    }

    /// Pads it with identities to `joints` (at most [`MAX_JOINTS`]): a
    /// mesh naming joints past its skin's holds their vertices rigidly.
    pub fn pad_to(&mut self, joints: usize) {
        let joints = joints.min(MAX_JOINTS);
        if self.rows.len() < joints {
            self.rows.resize(joints, rows(&Affine3A::IDENTITY));
        }
    }

    /// How many joints.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Joint `index`'s matrix; the identity past the last.
    pub fn matrix(&self, index: usize) -> Affine3A {
        let Some(r) = self.rows.get(index) else {
            return Affine3A::IDENTITY;
        };
        let col = |c: usize| Vec3A::new(r[0][c], r[1][c], r[2][c]);
        Affine3A {
            matrix3: Mat3A::from_cols(col(0), col(1), col(2)),
            translation: col(3),
        }
    }

    /// The bytes the uniform block's first [`len`](Self::len) matrices
    /// hold.
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.rows)
    }
}

/// `m`'s rows, the translation in `w`; the identity's when not finite.
fn rows(m: &Affine3A) -> [[f32; 4]; 3] {
    let m = if m.is_finite() {
        *m
    } else {
        Affine3A::IDENTITY
    };
    let l = m.matrix3;
    let t = m.translation;
    [
        [l.x_axis.x, l.y_axis.x, l.z_axis.x, t.x],
        [l.x_axis.y, l.y_axis.y, l.z_axis.y, t.y],
        [l.x_axis.z, l.y_axis.z, l.z_axis.z, t.z],
    ]
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::*;

    #[test]
    fn a_palette_holds_256_joints_and_refuses_257_with_the_reason() {
        let full = JointPalette3D::identity(MAX_JOINTS).expect("256 fit");
        assert_eq!(full.len(), 256);
        assert_eq!(full.bytes().len() as u64, PALETTE_BYTES);
        assert_eq!(PALETTE_BYTES, 12 * 1024, "12 KiB, inside WebGL2's 16 KiB");
        let refused = JointPalette3D::identity(257).expect_err("257 do not");
        assert_eq!(refused, SkinRefused::TooManyJoints { joints: 257 });
        let said = refused.to_string();
        assert!(said.contains("257") && said.contains("256"), "{said}");
    }

    #[test]
    fn matrices_round_trip_as_rows_and_broken_ones_are_the_identity() {
        let m = Affine3A::from_scale_rotation_translation(
            Vec3::new(1.0, 2.0, 3.0),
            Quat::from_rotation_y(0.7),
            Vec3::new(4.0, 5.0, 6.0),
        );
        let mut palette =
            JointPalette3D::new(&[m, Affine3A::from_translation(Vec3::NAN)]).expect("fits");
        assert!(palette.matrix(0).abs_diff_eq(m, 1e-6));
        assert_eq!(palette.matrix(1), Affine3A::IDENTITY);
        assert_eq!(palette.matrix(7), Affine3A::IDENTITY);
        let row: [f32; 4] = bytemuck::cast_slice::<u8, f32>(palette.bytes())[0..4]
            .try_into()
            .expect("four");
        assert_eq!(row[3], 4.0, "the translation in w");
        palette.pad_to(5);
        assert_eq!(palette.len(), 5);
        palette.pad_to(1000);
        assert_eq!(palette.len(), MAX_JOINTS);
    }

    #[test]
    fn a_palette_refilled_keeps_its_storage_and_refuses_past_the_limit() {
        let mut palette = JointPalette3D::identity(4).expect("fits");
        let storage = palette.bytes().as_ptr();
        let moved = Affine3A::from_translation(Vec3::new(0.0, 1.0, 0.0));
        palette.fill([moved; 3]).expect("fits");
        assert_eq!(palette.len(), 3);
        assert_eq!(palette.matrix(2), moved);
        assert_eq!(palette.bytes().as_ptr(), storage, "no new storage");
        let refused = palette.fill(std::iter::repeat_n(moved, MAX_JOINTS + 1));
        assert_eq!(refused, Err(SkinRefused::TooManyJoints { joints: 257 }));
        assert!(palette.is_empty(), "nothing half-filled is drawn");
    }
}
