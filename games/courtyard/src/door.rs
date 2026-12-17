//! The door's panel: a UI panel on the north wall beside the doorway
//! whose Open and Close buttons swing the door on its hinge (stage 179b).
//!
//! The door is the server's physics, so the buttons only ask: a client's
//! click is sent to the server as a [`DoorCommand`], and where the match
//! is decided — a server, or a run alone — the command aims the hinge's
//! motor at the angle ([`DoorDrive`]). The motor runs until the door is
//! there, then stops, and the hinge's spring, its rest moved to the same
//! angle, keeps it there: a player still pushes the door, and it swings
//! back to where it was last sent.

use fanalor_core::net::{ChannelId, PeerId};
use fanalor_core::Net;
use fanalor_ecs::{Entity, World};
use fanalor_scene::joint::Motor;
use fanalor_scene::{Joint3D, JointKind3D, Name, Transform3D, UiControls};
use serde::{Deserialize, Serialize};

/// The door's body, on its hinge.
pub const DOOR: &str = "Door";
/// The panel beside the doorway.
pub const PANEL: &str = "Door Panel";
/// The panel's button that opens the door.
pub const OPEN: &str = "Door Open";
/// The panel's button that closes it.
pub const CLOSE: &str = "Door Close";

/// The channel a client's commands go to the server on: the default
/// layout's reliable, ordered one, which no part of the engine claims.
pub const CHANNEL: ChannelId = ChannelId::RELIABLE_ORDERED;

/// How fast the motor turns the door, radians a second, at most.
pub const MAX_SPEED: f32 = 2.5;
/// The motor's speed for each radian the door is from where it is sent:
/// it slows as it gets there.
pub const GAIN: f32 = 4.0;
/// How near, in radians, the door is where it was sent when the motor
/// stops: 2°.
pub const SETTLED: f32 = 2.0 * std::f32::consts::PI / 180.0;
/// The motor's torque when the scene's hinge has no motor of its own.
pub const TORQUE: f32 = 60.0;

/// What a button on the panel asks the server for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorCommand {
    /// Swing the door open, 90° into the garden.
    Open,
    /// Swing it shut.
    Close,
}

impl DoorCommand {
    /// The hinge's angle it sends the door to, in radians: about the
    /// hinge's axis (up), counter-clockwise from above — open is the
    /// door's free edge swung north, away from the yard.
    pub fn angle(self) -> f32 {
        match self {
            Self::Open => std::f32::consts::FRAC_PI_2,
            Self::Close => 0.0,
        }
    }
}

/// The command this frame's clicks on the panel give, the last button's
/// if both were.
pub fn clicked(world: &World, ui: &UiControls) -> Option<DoorCommand> {
    let mut command = None;
    for (name, said) in [(OPEN, DoorCommand::Open), (CLOSE, DoorCommand::Close)] {
        if named(world, name).is_some_and(|button| ui.clicked(button)) {
            command = Some(said);
        }
    }
    command
}

/// Sends `command` to the server, from a client. A command not queued —
/// the connection gone — is said and dropped: the click is not retried.
pub fn send(net: &mut Net, command: DoorCommand) {
    if let Err(e) = net.send_message(PeerId::SERVER, CHANNEL, &command) {
        log::warn!("courtyard: the door's {command:?} was not sent: {e}");
    }
}

/// The commands this frame brought the server, with who sent each. A
/// message on [`CHANNEL`] that is not one is said and skipped.
pub fn received(net: &Net) -> Vec<(PeerId, DoorCommand)> {
    net.received()
        .iter()
        .filter(|message| message.channel == CHANNEL)
        .filter_map(|message| match message.decode::<DoorCommand>() {
            Ok(command) => Some((message.from, command)),
            Err(e) => {
                log::warn!(
                    "courtyard: {} sent a message that is no door command: {e}",
                    net.who(message.from)
                );
                None
            }
        })
        .collect()
}

/// The door's angle on its hinge, radians: its turn about up from where
/// the scene placed it, within half a turn either way.
pub fn angle(world: &World) -> Option<f32> {
    let door = named(world, DOOR)?;
    let q = world.get::<Transform3D>(door)?.rotation;
    // The twist about y of the swing-twist split: exact for a door that
    // only turns on its hinge, and the hinge's own reading when tilted.
    let turn = 2.0 * q.y.atan2(q.w);
    Some(wrap(turn))
}

fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if angle > PI {
        angle - TAU
    } else if angle < -PI {
        angle + TAU
    } else {
        angle
    }
}

fn named(world: &World, name: &str) -> Option<Entity> {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
}

/// The door's motor where the match is decided: the angle it was last
/// sent to, until it is there.
#[derive(Debug, Default)]
pub struct DoorDrive {
    target: Option<f32>,
}

impl DoorDrive {
    /// Sends the door to `command`'s angle: the hinge's spring rests there
    /// from now on, and the motor turns it there.
    pub fn aim(&mut self, world: &mut World, command: DoorCommand) {
        let target = command.angle();
        let Some(JointKind3D::Hinge { spring, .. }) = hinge(world) else {
            log::warn!("courtyard: no hinged {DOOR} for the panel to swing");
            return;
        };
        if let Some(spring) = spring {
            spring.rest = target;
        }
        self.target = Some(target);
    }

    /// Where the door is being sent, if it is not there yet.
    pub fn target(&self) -> Option<f32> {
        self.target
    }

    /// One fixed step: the motor's speed set from how far the door is from
    /// where it was sent — none once it is there.
    pub fn drive(&mut self, world: &mut World) {
        let Some(target) = self.target else {
            return;
        };
        let Some(now) = angle(world) else {
            self.target = None;
            return;
        };
        let off = target - now;
        let speed = if off.abs() < SETTLED {
            self.target = None;
            0.0
        } else {
            (GAIN * off).clamp(-MAX_SPEED, MAX_SPEED)
        };
        if let Some(JointKind3D::Hinge { motor, .. }) = hinge(world) {
            let max_torque = motor.map_or(TORQUE, |m| m.max_torque);
            *motor = Some(Motor { speed, max_torque });
        }
    }
}

/// The door's hinge, to change.
fn hinge(world: &mut World) -> Option<&mut JointKind3D> {
    let door = named(world, DOOR)?;
    world
        .get_mut::<Joint3D>(door)
        .map(|joint| &mut joint.kind)
        .filter(|kind| matches!(kind, JointKind3D::Hinge { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_core::net::{decode, encode};
    use fanalor_render::glam::{Quat, Vec3};
    use fanalor_scene::joint::RestSpring;

    fn door(world: &mut World, turned: f32) -> Entity {
        let door = world.spawn();
        world.insert(door, Name::new(DOOR));
        world.insert(
            door,
            Transform3D::from_translation(Vec3::ZERO).with_rotation(Quat::from_rotation_y(turned)),
        );
        world.insert(
            door,
            Joint3D {
                kind: JointKind3D::Hinge {
                    axis: Vec3::Y,
                    limit: None,
                    motor: Some(Motor {
                        speed: 0.0,
                        max_torque: 40.0,
                    }),
                    spring: Some(RestSpring {
                        hertz: 0.15,
                        damping_ratio: 1.0,
                        rest: 0.0,
                    }),
                },
                ..Joint3D::default()
            },
        );
        door
    }

    fn hinge_of(world: &World, door: Entity) -> (f32, f32, f32) {
        match world.get::<Joint3D>(door).map(|j| j.kind) {
            Some(JointKind3D::Hinge {
                motor: Some(m),
                spring: Some(s),
                ..
            }) => (m.speed, m.max_torque, s.rest),
            other => panic!("a hinge with a motor and a spring: {other:?}"),
        }
    }

    #[test]
    fn a_command_goes_over_the_wire_whole() {
        for command in [DoorCommand::Open, DoorCommand::Close] {
            let back: DoorCommand = decode(&encode(&command).expect("encodes")).expect("decodes");
            assert_eq!(back, command);
        }
    }

    #[test]
    fn the_angle_is_the_turn_about_up_either_way() {
        for degrees in [0.0f32, 45.0, 90.0, -90.0, 179.0, -179.0] {
            let mut world = World::new();
            door(&mut world, degrees.to_radians());
            let read = angle(&world).expect("a door").to_degrees();
            assert!((read - degrees).abs() < 1e-3, "{degrees}: {read}");
        }
        assert_eq!(angle(&World::new()), None, "no door, no angle");
    }

    #[test]
    fn the_motor_turns_the_door_towards_its_angle_and_stops_there() {
        let mut world = World::new();
        let shut = door(&mut world, 0.0);
        let mut drive = DoorDrive::default();
        drive.aim(&mut world, DoorCommand::Open);
        drive.drive(&mut world);
        let (speed, torque, rest) = hinge_of(&world, shut);
        assert_eq!((speed, torque), (MAX_SPEED, 40.0), "full speed, its torque");
        assert_eq!(rest, DoorCommand::Open.angle(), "the spring rests open");
        // Nearly there: slower; there: stopped, and the drive done.
        world.insert(
            shut,
            Transform3D::default().with_rotation(Quat::from_rotation_y(80f32.to_radians())),
        );
        drive.drive(&mut world);
        let (speed, ..) = hinge_of(&world, shut);
        assert!(speed > 0.0 && speed < MAX_SPEED, "{speed}");
        world.insert(
            shut,
            Transform3D::default().with_rotation(Quat::from_rotation_y(89.5f32.to_radians())),
        );
        drive.drive(&mut world);
        assert_eq!(hinge_of(&world, shut).0, 0.0);
        assert_eq!(drive.target(), None);
        // Close turns it back the other way.
        drive.aim(&mut world, DoorCommand::Close);
        drive.drive(&mut world);
        assert_eq!(hinge_of(&world, shut).0, -MAX_SPEED);
    }

    #[test]
    fn no_door_or_no_hinge_is_said_and_nothing_moves() {
        let mut world = World::new();
        let mut drive = DoorDrive::default();
        drive.aim(&mut world, DoorCommand::Open);
        assert_eq!(drive.target(), None, "no door: nothing to drive");
        drive.drive(&mut world);
        let door = world.spawn();
        world.insert(door, Name::new(DOOR));
        world.insert(door, Transform3D::default());
        drive.aim(&mut world, DoorCommand::Open);
        assert_eq!(drive.target(), None, "no hinge: nothing to drive");
    }
}
