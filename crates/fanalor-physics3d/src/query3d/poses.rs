//! A table of colliders placed elsewhere than where the world has them:
//! what a rewound query reads in place of the world's poses.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::Entity;
use fanalor_scene::{Collider3D, Transform3D};

/// Per collider entity: the collider and its world transform to query it
/// at, or `None` for one no query finds. An entity not in it is read from
/// the world.
pub(crate) type Poses3D = FastMap<Entity, Option<(Collider3D, Transform3D)>>;
