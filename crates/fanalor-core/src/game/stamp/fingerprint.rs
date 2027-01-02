//! The fingerprint of the engine types a game library and its host share.

use std::any::TypeId;
use std::hash::{Hash, Hasher};

/// The types a game and its host hand each other or both read the world
/// through, hashed with their layouts. A difference in any — another
/// feature set of a dependency, another `-C` flag, an edited source — moves
/// the hash.
pub(super) fn fingerprint() -> u64 {
    fn mix<T: ?Sized + 'static>(hasher: &mut impl Hasher) {
        TypeId::of::<T>().hash(hasher);
    }
    fn layout<T>(hasher: &mut impl Hasher) {
        std::mem::size_of::<T>().hash(hasher);
        std::mem::align_of::<T>().hash(hasher);
    }
    fn component<T: 'static>(hasher: &mut impl Hasher) {
        mix::<T>(hasher);
        layout::<T>(hasher);
    }
    // SipHash with fixed keys: the same answer in every process.
    let mut hasher = std::hash::DefaultHasher::new();
    mix::<dyn crate::Game>(&mut hasher);
    mix::<crate::Tick<'static>>(&mut hasher);
    mix::<fanalor_ecs::World>(&mut hasher);
    mix::<fanalor_ecs::Entity>(&mut hasher);
    mix::<fanalor_scene::ComponentRegistry>(&mut hasher);
    // The components the sample games read out of the world directly, and
    // the camera rig a game drives (`add_trauma`, a group's targets). A
    // `TypeId` moves with the crate's metadata, not with a field added, so
    // each is hashed with its layout too: a library built before
    // `CharacterBody2D` grew a field would otherwise pass and read
    // garbage through it.
    component::<fanalor_scene::Transform2D>(&mut hasher);
    component::<fanalor_scene::Sprite2D>(&mut hasher);
    component::<fanalor_scene::RigidBody2D>(&mut hasher);
    component::<fanalor_scene::Collider2D>(&mut hasher);
    component::<fanalor_scene::Sensor>(&mut hasher);
    component::<fanalor_scene::CharacterBody2D>(&mut hasher);
    component::<fanalor_scene::CharacterContact2D>(&mut hasher);
    component::<fanalor_scene::Camera2D>(&mut hasher);
    component::<fanalor_scene::CameraFollow2D>(&mut hasher);
    component::<fanalor_scene::CameraShake>(&mut hasher);
    // A 3D character and its camera, as their 2D twins above, the 3D
    // body, collider and transform a game reads and writes beside them,
    // and what a game's tick hands `move_and_slide` and the 3D queries and
    // reads back.
    component::<fanalor_scene::Transform3D>(&mut hasher);
    component::<fanalor_scene::RigidBody3D>(&mut hasher);
    component::<fanalor_scene::Collider3D>(&mut hasher);
    component::<fanalor_scene::CharacterBody3D>(&mut hasher);
    component::<fanalor_scene::CharacterContact3D>(&mut hasher);
    component::<fanalor_scene::CameraFollow3D>(&mut hasher);
    component::<fanalor_scene::QueryFilter>(&mut hasher);
    component::<fanalor_physics3d::Slide3D>(&mut hasher);
    component::<fanalor_physics3d::RayHit3D>(&mut hasher);
    component::<fanalor_physics3d::ShapeHit3D>(&mut hasher);
    // 3D IK (stage 176): a game sets a limb's or a look's target and
    // weight each frame, in its `late_update`.
    component::<fanalor_scene::TwoBoneIk3D>(&mut hasher);
    component::<fanalor_scene::LookAt3D>(&mut hasher);
    // Ragdolls (stage 177a): a game switches one on and reads its parts.
    component::<fanalor_scene::Ragdoll3D>(&mut hasher);
    component::<fanalor_scene::RagdollPart3D>(&mut hasher);
    component::<fanalor_scene::Name>(&mut hasher);
    component::<fanalor_scene::Text>(&mut hasher);
    component::<fanalor_scene::AudioSource>(&mut hasher);
    component::<fanalor_scene::ParticleEmitter2D>(&mut hasher);
    component::<fanalor_scene::ParticleEmitter3D>(&mut hasher);
    component::<fanalor_scene::Decal3D>(&mut hasher);
    component::<fanalor_scene::PrefabInstance>(&mut hasher);
    component::<fanalor_scene::PrefabPart>(&mut hasher);
    component::<fanalor_scene::Tilemap>(&mut hasher);
    // Pose interpolation: a game marks what its fixed tick moves, and its
    // `reset_interpolation` writes the ticks the host remembers.
    component::<fanalor_scene::InterpolatedPose>(&mut hasher);
    component::<fanalor_scene::physics_interpolation::TickPoses<fanalor_scene::Transform2D>>(
        &mut hasher,
    );
    component::<fanalor_scene::physics_interpolation::TickPoses<fanalor_scene::Transform3D>>(
        &mut hasher,
    );
    // Replication: a game marks its entities and hands the host its config.
    component::<fanalor_scene::Replicated>(&mut hasher);
    component::<fanalor_replication::NetOwner>(&mut hasher);
    component::<fanalor_replication::ReplicationConfig>(&mut hasher);
    // Lag compensation: a game marks what is rewound, bounds it in the
    // config (a field of `ReplicationConfig`, so also in its layout), and
    // reads the past through `Rewound2D` and the view time its clients send.
    component::<fanalor_scene::LagCompensated>(&mut hasher);
    component::<fanalor_replication::LagCompensation>(&mut hasher);
    component::<fanalor_replication::ViewTime>(&mut hasher);
    component::<fanalor_replication::MeasuredLag>(&mut hasher);
    // What `tick.net.stats` hands a game; it grew `rtt_variation`.
    component::<fanalor_net::ConnectionStats>(&mut hasher);
    component::<fanalor_physics2d::Rewound2D<'static>>(&mut hasher);
    component::<fanalor_physics2d::PoseHistory2D>(&mut hasher);
    // 3D lag compensation (stage 156) and the contact a rolled-back
    // prediction re-derives.
    component::<fanalor_physics3d::Rewound3D<'static>>(&mut hasher);
    component::<fanalor_physics3d::PoseHistory3D>(&mut hasher);
    component::<fanalor_scene::Transform3DWire>(&mut hasher);
    component::<fanalor_net::NetConfig>(&mut hasher);
    // The lobby and LAN discovery: what `tick.net.lobby()` hands a game,
    // the events it reads, what it configures and the servers it lists.
    component::<fanalor_net::LobbyConfig>(&mut hasher);
    component::<fanalor_net::LobbySession>(&mut hasher);
    component::<fanalor_net::Lobby>(&mut hasher);
    component::<fanalor_net::LobbyEntry>(&mut hasher);
    component::<fanalor_net::LobbyEvent>(&mut hasher);
    component::<fanalor_net::LobbyError>(&mut hasher);
    component::<fanalor_net::LobbyPhase>(&mut hasher);
    component::<fanalor_net::LobbyRefusal>(&mut hasher);
    component::<fanalor_net::ServerInfo>(&mut hasher);
    component::<fanalor_net::SearchOptions>(&mut hasher);
    component::<fanalor_net::Advertise>(&mut hasher);
    component::<fanalor_net::Advert>(&mut hasher);
    component::<fanalor_net::DiscoveryLimits>(&mut hasher);
    component::<fanalor_net::DiscoveryScope>(&mut hasher);
    component::<fanalor_net::DiscoveryError>(&mut hasher);
    component::<fanalor_net::LanSearch>(&mut hasher);
    component::<fanalor_net::HostOptions>(&mut hasher);
    component::<crate::lobby::LobbyScreen>(&mut hasher);
    component::<crate::lobby::LobbyScreenConfig>(&mut hasher);
    component::<crate::lobby::LobbyScreenError>(&mut hasher);
    component::<crate::lobby::LobbyOutcome>(&mut hasher);
    mix::<fanalor_physics2d::CollisionEvent2D>(&mut hasher);
    mix::<fanalor_physics2d::JointBroken2D>(&mut hasher);
    mix::<fanalor_physics3d::CollisionEvent3D>(&mut hasher);
    mix::<fanalor_physics3d::JointBroken3D>(&mut hasher);
    mix::<fanalor_render::glam::Vec2>(&mut hasher);
    mix::<String>(&mut hasher);
    // A field added to the tick — 152's `physics_3d` and `gravity_3d` —
    // moves where the game reads every one after it; and the 3D world it
    // hands a game is read through by `move_and_slide` and the queries.
    layout::<crate::Tick<'static>>(&mut hasher);
    layout::<fanalor_physics3d::PhysicsWorld3D>(&mut hasher);
    layout::<fanalor_ecs::World>(&mut hasher);
    layout::<fanalor_scene::ComponentRegistry>(&mut hasher);
    hasher.finish()
}
