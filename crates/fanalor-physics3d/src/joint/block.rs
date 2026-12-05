//! Small linear systems a joint solves at once: the anchors' three rows, a
//! held turn's three, a hinge's or a slider's two.

use fanalor_render::glam::{Mat3, Vec2, Vec3};

/// Below this, a determinant is zero against its diagonal: 2D's
/// relative test (`solver/joint/block.rs`), since the determinant goes as
/// the inverse mass cubed and a fixed threshold would drop a heavy body.
const SINGULAR: f32 = 1.0e-6;

/// `k⁻¹ rhs` for a symmetric `k`. Singular — an axis locked, a body that
/// cannot turn — it falls back to each row on its own (Jacobi), skipping
/// rows nothing can move along; `None` if no row can move.
pub(super) fn solve3(k: Mat3, rhs: Vec3) -> Option<Vec3> {
    let diagonal = Vec3::new(k.x_axis.x, k.y_axis.y, k.z_axis.z);
    let scale = diagonal.x * diagonal.y * diagonal.z;
    let det = k.determinant();
    if scale > 0.0 && det > SINGULAR * scale && det.is_finite() {
        let solved = k.inverse() * rhs;
        if solved.is_finite() {
            return Some(solved);
        }
    }
    let each = |d: f32, r: f32| if d > 0.0 { r / d } else { 0.0 };
    (diagonal.max_element() > 0.0).then(|| {
        Vec3::new(
            each(diagonal.x, rhs.x),
            each(diagonal.y, rhs.y),
            each(diagonal.z, rhs.z),
        )
    })
}

/// `k⁻¹ rhs` for the symmetric 2×2 `[[k11, k12], [k12, k22]]`, with
/// [`solve3`]'s fallback.
pub(super) fn solve2(k11: f32, k12: f32, k22: f32, rhs: Vec2) -> Option<Vec2> {
    let scale = k11 * k22;
    let det = k11 * k22 - k12 * k12;
    if scale > 0.0 && det > SINGULAR * scale && det.is_finite() {
        let inverse = 1.0 / det;
        return Some(Vec2::new(
            inverse * (k22 * rhs.x - k12 * rhs.y),
            inverse * (k11 * rhs.y - k12 * rhs.x),
        ));
    }
    let each = |d: f32, r: f32| if d > 0.0 { r / d } else { 0.0 };
    (k11 > 0.0 || k22 > 0.0).then(|| Vec2::new(each(k11, rhs.x), each(k22, rhs.y)))
}

/// The cross-product matrix of `v`: `skew(v) · u = v × u`.
pub(super) fn skew(v: Vec3) -> Mat3 {
    Mat3::from_cols(
        Vec3::new(0.0, v.z, -v.y),
        Vec3::new(-v.z, 0.0, v.x),
        Vec3::new(v.y, -v.x, 0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_regular_system_is_solved_and_a_singular_one_row_by_row() {
        let k = Mat3::from_cols(
            Vec3::new(2.0, 0.5, 0.0),
            Vec3::new(0.5, 3.0, 0.0),
            Vec3::new(0.0, 0.0, 4.0),
        );
        let x = Vec3::new(1.0, -2.0, 0.5);
        let solved = solve3(k, k * x).expect("regular");
        assert!((solved - x).length() < 1e-5, "{solved}");
        // A locked axis: the third row moves nothing, the others still do.
        let locked = Mat3::from_diagonal(Vec3::new(2.0, 4.0, 0.0));
        let solved = solve3(locked, Vec3::new(2.0, 4.0, 9.0)).expect("two rows move");
        assert_eq!(solved, Vec3::new(1.0, 1.0, 0.0));
        assert!(solve3(Mat3::ZERO, Vec3::ONE).is_none());
        let pair = solve2(2.0, 0.5, 3.0, Vec2::new(2.0 * 1.0 + 0.5 * -2.0, 0.5 - 6.0));
        assert!((pair.expect("regular") - Vec2::new(1.0, -2.0)).length() < 1e-5);
    }

    #[test]
    fn skew_is_the_cross_product() {
        let (v, u) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(-2.0, 0.5, 4.0));
        assert!((skew(v) * u - v.cross(u)).length() < 1e-6);
    }
}
