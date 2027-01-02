//! Who steers this run's player: the keys, or a bot going for the gems —
//! either tagging another player in reach.

use fanalor_core::Input;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::Transform3D;

use crate::steer::camera_turn;
use crate::{tag, Gem, Steer, Tag};

/// How far from the camera's forward, in radians, a player the keys tag is
/// looked for: the nearest within this cone and the tag's reach is aimed
/// at, so a third-person camera with no crosshair still tags what it
/// faces.
const TAG_CONE: f32 = 0.6;

/// Who steers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pilot {
    /// The move and run actions of `assets/default.input.ron`, against the
    /// camera; `tag` tags the player the camera faces.
    #[default]
    Keys,
    /// To the nearest gem, tagging whoever is in reach: what a test, or a
    /// match short of players, plays with.
    Bot,
    /// Nobody: it stands, while the options are over the game.
    Still,
}

impl Pilot {
    /// This step's input for `player`, as this run's world has it: the tag
    /// held whenever it is wanted — whether it fires is the step's to say
    /// ([`crate::Tag`]) — numbered from `held`, which counts the ticks.
    pub(crate) fn steer(
        &self,
        input: &Input,
        world: &World,
        player: Entity,
        held: &mut u16,
    ) -> Steer {
        let steer = match self {
            Self::Keys => Steer::read(input, world),
            Self::Bot => to_nearest_gem(world, player),
            Self::Still => return Steer::default(),
        };
        let wants = match self {
            Self::Keys => input.action("tag").is_held(),
            Self::Bot => !tag::targets(world, player).is_empty(),
            Self::Still => false,
        };
        if !wants {
            return steer;
        }
        let Some(aim) = self.aim(world, player) else {
            return steer;
        };
        let held_tag = Tag::along(aim, *held);
        if held_tag.is_some() {
            *held = held.wrapping_add(1);
        }
        steer.tagging(held_tag)
    }

    /// Where a tag from `player` goes: the bot at the nearest player in
    /// reach; the keys at the nearest one within [`TAG_CONE`] of the
    /// camera's forward, or straight along it; nowhere standing still.
    pub(crate) fn aim(&self, world: &World, player: Entity) -> Option<Vec3> {
        let targets = tag::targets(world, player);
        match self {
            Self::Bot => targets.first().map(|(_, to)| *to),
            Self::Keys => {
                let forward = camera_turn(world) * Vec3::NEG_Z;
                let faced = targets
                    .iter()
                    .find(|(_, to)| to.angle_between(forward) <= TAG_CONE)
                    .map(|(_, to)| *to);
                Some(faced.unwrap_or(forward))
            }
            Self::Still => None,
        }
    }
}

/// Walking to the nearest gem this world has, standing with none.
fn to_nearest_gem(world: &World, player: Entity) -> Steer {
    let Some(at) = world.get::<Transform3D>(player).map(|t| t.translation) else {
        return Steer::default();
    };
    let nearest = world
        .query::<Gem>()
        .filter_map(|(gem, _)| world.get::<Transform3D>(gem))
        .map(|t| Vec2::new(t.translation.x - at.x, t.translation.z - at.z))
        .filter(|to| to.is_finite())
        .min_by(|a, b| a.length().total_cmp(&b.length()));
    match nearest {
        Some(to) if to.length() > 0.05 => Steer::over_ground(to.normalize_or_zero(), false),
        _ => Steer::default(),
    }
}
