//! Lag compensation for 3D colliders through `tick.net`: the 2D calls'
//! twins over `fanalor-physics3d`'s pose history, under the same bound.
//!
//! The moment a peer is rewound to is the dimension-free part —
//! [`Net::rewind_target`], from the view time its input carried and the
//! lag the server measured — so a game shooting in 3D asks
//! [`Net::rewound_3d`] where a 2D one asks [`Net::rewound`], and both
//! answer the same tick.

use fanalor_ecs::{Entity, World};
use fanalor_net::PeerId;
use fanalor_physics3d::{PhysicsWorld3D, PoseHistory3D, Rewound3D};
use fanalor_replication::{Replication, ReplicationServer};
use fanalor_scene::hierarchy::{self, MAX_DEPTH};
use fanalor_scene::Collider3D;

use crate::app::tick_net::Net;

impl Net {
    /// The 3D world as `peer` saw it when it made this step's input: its
    /// lag-compensated `Collider3D`s — on a `LagCompensated` entity or
    /// under one, a body's compound whole — at
    /// [`rewind_target`](Self::rewind_target), interpolated between the
    /// two server ticks around it, and every replicated collider out of
    /// `peer`'s interest hidden. Everything not marked is queried where it
    /// is now; `physics` (`tick.physics_3d`) lends the geometry. Read it in
    /// the fixed tick, where [`input`](Self::input) is this step's.
    ///
    /// The world as it is (still with what `peer` was not sent hidden)
    /// off a server, with lag compensation off, with no input from `peer`
    /// this step, and for the listen server's own player.
    pub fn rewound_3d<'w>(
        &self,
        world: &'w World,
        physics: &'w PhysicsWorld3D,
        peer: PeerId,
    ) -> Rewound3D<'w> {
        let mut rewound = match (self.lag_3d.as_ref(), self.rewind_target(peer)) {
            (Some(history), Some(target)) => history.rewound(world, physics, target),
            _ => Rewound3D::live(world, physics),
        };
        if let Some(server) = self.replication.as_ref().and_then(Replication::server) {
            hide_unsent(server, peer, &mut rewound);
        }
        rewound
    }

    /// The 3D world at `tick` (fractional server ticks), within the bound
    /// [`rewound_to`](Self::rewound_to) keeps: for a game's own rewinds. The
    /// world as it is off a replicating server or with lag compensation
    /// off.
    pub fn rewound_to_3d<'w>(
        &self,
        world: &'w World,
        physics: &'w PhysicsWorld3D,
        tick: f64,
    ) -> Rewound3D<'w> {
        let server = self.replication.as_ref().and_then(Replication::server);
        let lag = server.and_then(|s| s.config().lag_compensation);
        let (Some(server), Some(lag), Some(history)) = (server, lag, self.lag_3d.as_ref()) else {
            return Rewound3D::live(world, physics);
        };
        let Some(newest) = history.newest().map(f64::from) else {
            return Rewound3D::live(world, physics);
        };
        match fanalor_replication::ViewTime::from_ticks(tick) {
            Some(view) => history.rewound(
                world,
                physics,
                lag.target(Some(view), newest, server.step(), lag.max_rewind),
            ),
            None => Rewound3D::live(world, physics),
        }
    }

    /// The server's 3D pose history, while lag compensation runs.
    pub fn pose_history_3d(&self) -> Option<&PoseHistory3D> {
        let server = self.replication.as_ref()?.server()?;
        server.config().lag_compensation?;
        self.lag_3d.as_ref()
    }
}

/// Hides from `rewound` every 3D collider whose replicated entity — itself,
/// or the nearest one above it, as a compound's pieces travel with their
/// root — was not relevant to `peer` at the last snapshot. Nothing for a
/// peer that is not one of the server's clients, nor without interest
/// management; what is not replicated at all (the level) stays.
fn hide_unsent(server: &ReplicationServer, peer: PeerId, rewound: &mut Rewound3D<'_>) {
    if server.interest().is_none() || server.stats(peer).is_none() {
        return;
    }
    let world = rewound.world();
    let unsent: Vec<Entity> = world
        .query::<Collider3D>()
        .map(|(entity, _)| entity)
        .filter(|&entity| {
            replicated_root(server, world, entity)
                .is_some_and(|root| !server.is_relevant(peer, root))
        })
        .collect();
    for entity in unsent {
        rewound.hide(entity);
    }
}

/// `entity`, or the nearest entity above it, that the server replicates.
fn replicated_root(server: &ReplicationServer, world: &World, entity: Entity) -> Option<Entity> {
    let mut cursor = entity;
    for _ in 0..=MAX_DEPTH {
        if server.net_id(cursor).is_some() {
            return Some(cursor);
        }
        cursor = hierarchy::parent_of(world, cursor)?;
    }
    None
}
