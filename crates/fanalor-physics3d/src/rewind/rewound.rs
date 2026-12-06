//! The queries of [`crate::query3d`], asked of the world as it was.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{ColliderShape3D, Transform3D};
use parry3d::bounding_volume::Aabb;

use crate::query3d::{
    cast_among, gather_among, overlap_among, query_shape, ray_among, swept, Poses3D, QueryFilter,
    RayHit3D, ShapeHit3D, TOUCH,
};
use crate::{usable, PhysicsWorld3D};

/// The 3D world with its lag-compensated colliders put back to one moment
/// of the past — or the world as it is ([`live`](Self::live)). Made by
/// [`PoseHistory3D::rewound`](super::PoseHistory3D::rewound); every query
/// here is [`crate::query3d`]'s, reading the past poses in place of the
/// world's and the world for everything else.
///
/// It borrows the world and the physics world's shapes, and changes
/// nothing in either.
pub struct Rewound3D<'w> {
    world: &'w World,
    physics: &'w PhysicsWorld3D,
    /// `None`: the world as it is.
    poses: Option<Poses3D>,
    tick: Option<f64>,
}

impl std::fmt::Debug for Rewound3D<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rewound3D")
            .field("tick", &self.tick)
            .field("poses", &self.poses.as_ref().map(|p| p.len()))
            .finish_non_exhaustive()
    }
}

impl<'w> Rewound3D<'w> {
    /// The world as it is: every query is [`crate::query3d`]'s own.
    pub fn live(world: &'w World, physics: &'w PhysicsWorld3D) -> Self {
        Self {
            world,
            physics,
            poses: None,
            tick: None,
        }
    }

    pub(super) fn past(
        world: &'w World,
        physics: &'w PhysicsWorld3D,
        poses: Poses3D,
        tick: f64,
    ) -> Self {
        Self {
            world,
            physics,
            poses: Some(poses),
            tick: Some(tick),
        }
    }

    /// The moment it is, in ticks; `None` for the world as it is.
    pub fn tick(&self) -> Option<f64> {
        self.tick
    }

    /// The world it reads.
    pub fn world(&self) -> &'w World {
        self.world
    }

    /// Where a query finds the collider on `entity`, in world space: its
    /// past pose if it is lag-compensated, its composed pose now if not;
    /// `None` when the query cannot find it — not there at that moment,
    /// hidden, or a transform that cannot be composed.
    pub fn pose(&self, entity: Entity) -> Option<Transform3D> {
        match self.poses.as_ref().and_then(|poses| poses.get(&entity)) {
            Some(Some((_, transform))) => Some(*transform),
            Some(None) => None,
            None => usable::composed_pose(self.world, entity).ok(),
        }
    }

    /// The colliders given a pose of the past, or hidden: the
    /// lag-compensated ones. Empty for the world as it is.
    pub fn compensated(&self) -> impl Iterator<Item = Entity> + '_ {
        self.poses.iter().flat_map(|poses| poses.keys().copied())
    }

    /// Makes the collider on `entity` one no query here finds — one the
    /// asker had no copy of, out of its interest.
    pub fn hide(&mut self, entity: Entity) {
        self.poses
            .get_or_insert_with(Poses3D::default)
            .insert(entity, None);
    }

    /// [`crate::query3d::ray`] at this moment.
    pub fn ray(
        &self,
        origin: Vec3,
        direction: Vec3,
        max: f32,
        filter: QueryFilter,
    ) -> Option<RayHit3D> {
        let direction = direction.try_normalize()?;
        if !origin.is_finite() || max.is_nan() || max <= 0.0 {
            return None;
        }
        let end = origin + direction * max.min(1.0e6);
        let bounds = Aabb::new(origin.min(end), origin.max(end));
        ray_among(&self.gather(&filter, &bounds), origin, direction, max)
    }

    /// [`crate::query3d::shape_cast`] at this moment.
    pub fn shape_cast(
        &self,
        shape: &ColliderShape3D,
        at: &Transform3D,
        motion: Vec3,
        filter: QueryFilter,
    ) -> Option<ShapeHit3D> {
        if !motion.is_finite() {
            return None;
        }
        let (query, pose) = query_shape(shape, at)?;
        let bounds = swept(&*query, &pose, motion, TOUCH);
        cast_among(&self.gather(&filter, &bounds), &*query, &pose, motion)
    }

    /// [`crate::query3d::overlap`] at this moment.
    pub fn overlap(
        &self,
        shape: &ColliderShape3D,
        at: &Transform3D,
        filter: QueryFilter,
    ) -> Vec<Entity> {
        let Some((query, pose)) = query_shape(shape, at) else {
            return Vec::new();
        };
        let bounds = query.compute_aabb(&pose);
        overlap_among(self.gather(&filter, &bounds), &*query, &pose)
    }

    fn gather(&self, filter: &QueryFilter, bounds: &Aabb) -> Vec<crate::colliders::Placed> {
        gather_among(
            self.world,
            self.physics.shapes(),
            self.poses.as_ref(),
            filter,
            Some(bounds),
        )
    }
}
