//! One decal as a frame lays it.

use glam::{Affine3A, Vec3};

/// What a decal shows in its box, seen down its −Y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DecalShows3D {
    /// One of [`Decals3D::pictures`](super::Decals3D::pictures), over the
    /// whole box: its top toward the box's −Z, its right toward +X.
    Picture(u32),
    /// A disc touching the box's sides, sharp at any size.
    Disc,
    /// A ring touching the box's sides, its line drawn inward.
    Ring {
        /// How wide its line is, in the decal's own metres.
        width: f32,
    },
}

/// One decal: where its box is and what it lays on what is inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecalInstance3D {
    /// The world into the box's space, a row each: −½ to ½ inside.
    pub(super) to_box: [[f32; 4]; 3],
    /// The box across and along, in its own metres.
    pub(super) size: [f32; 2],
    /// What it shows.
    pub shows: DecalShows3D,
    /// Linear RGB, multiplying a picture's.
    pub color: [f32; 3],
    /// How much of it covers what is under it, 0 to 1.
    pub opacity: f32,
    /// How many times its colour it gives off as light.
    pub emission: f32,
    /// How much of it a face turned 90° or more from the box's +Y loses: 0
    /// none, 1 all.
    pub normal_fade: f32,
}

/// Why [`DecalInstance3D::new`] made none.
///
/// Non-exhaustive, so a `match` on it outside this crate keeps a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecalRefused {
    /// Its placement or its size is not a number: a broken transform, worth
    /// saying.
    NotFinite,
    /// Its box has no inside: a side of none, or a placement that flattens
    /// it.
    Empty,
}

impl DecalInstance3D {
    /// A white decal showing `shows`, whole, in a box `size` metres about
    /// `placement`'s origin, looking down its −Y.
    pub fn new(placement: Affine3A, size: Vec3, shows: DecalShows3D) -> Result<Self, DecalRefused> {
        if !placement.is_finite() || !size.is_finite() {
            return Err(DecalRefused::NotFinite);
        }
        let size = size.abs();
        let placed = placement * Affine3A::from_scale(size);
        if placed.matrix3.determinant() == 0.0 {
            return Err(DecalRefused::Empty);
        }
        let to_box = placed.inverse();
        // A box too small to invert: nothing of it would be seen either.
        if !to_box.is_finite() {
            return Err(DecalRefused::Empty);
        }
        let t = to_box.translation;
        let rows = [0, 1, 2].map(|i| {
            let row = to_box.matrix3.row(i);
            [row.x, row.y, row.z, t[i]]
        });
        Ok(Self {
            to_box: rows,
            size: [size.x, size.z],
            shows,
            color: [1.0; 3],
            opacity: 1.0,
            emission: 0.0,
            normal_fade: 0.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;

    #[test]
    fn a_point_of_the_box_is_within_half_of_its_middle() {
        let placement = Affine3A::from_scale_rotation_translation(
            Vec3::new(2.0, 1.0, 1.0),
            Quat::from_rotation_z(0.7),
            Vec3::new(5.0, -3.0, 2.0),
        );
        let size = Vec3::new(4.0, 2.0, 6.0);
        let decal = DecalInstance3D::new(placement, size, DecalShows3D::Disc).expect("a box");
        for corner in [Vec3::ONE, Vec3::new(-1.0, 1.0, -1.0), Vec3::ZERO] {
            let world = placement.transform_point3(corner * size * 0.5);
            let inside = decal
                .to_box
                .map(|row| glam::Vec4::from(row).dot(world.extend(1.0)));
            let off = (Vec3::from(inside) - corner * 0.5).length();
            assert!(off < 1.0e-5, "{corner}: {inside:?}");
        }
        assert_eq!(decal.size, [4.0, 6.0]);
    }

    #[test]
    fn a_box_of_nothing_and_a_broken_one_are_told_apart() {
        let of = |placement, size| DecalInstance3D::new(placement, size, DecalShows3D::Disc);
        let here = Affine3A::IDENTITY;
        for (size, why) in [
            (Vec3::new(1.0, 0.0, 1.0), DecalRefused::Empty),
            (Vec3::ZERO, DecalRefused::Empty),
            (Vec3::splat(1.0e-30), DecalRefused::Empty),
            (Vec3::new(f32::NAN, 1.0, 1.0), DecalRefused::NotFinite),
            (Vec3::splat(f32::INFINITY), DecalRefused::NotFinite),
        ] {
            assert_eq!(of(here, size), Err(why), "{size}");
        }
        let flat = Affine3A::from_scale(Vec3::new(1.0, 0.0, 1.0));
        assert_eq!(of(flat, Vec3::ONE), Err(DecalRefused::Empty));
        let lost = Affine3A::from_translation(Vec3::splat(f32::NAN));
        assert_eq!(of(lost, Vec3::ONE), Err(DecalRefused::NotFinite));
        // A side the wrong way round is the same box.
        assert!(of(here, Vec3::new(-2.0, 1.0, 1.0)).is_ok());
    }
}
