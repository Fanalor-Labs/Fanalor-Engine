//! What the footstep tests share: the courtyard played headless into an
//! `Audio` whose commands come back, each frame's footstep plays and
//! footfall events read off, and where each foot's sole is.
//!
//! Each footstep test file includes it with `#[path]`, after `session`.
// Shared by two test binaries, each of which uses only part of it.
#![allow(dead_code)]

use std::path::Path;
use std::sync::mpsc::{channel, Receiver};

use courtyard::Player;
use fanalor_audio::{Audio, Command};
use fanalor_core::Headless;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::world_matrix_3d;

use super::session;

/// The courtyard, its player spawned, its footsteps heard.
pub struct Yard {
    pub session: Headless,
    pub commands: Receiver<Command>,
    /// The player's entity.
    pub player: Entity,
    /// Its left and right shins.
    pub shins: [Entity; 2],
    /// How long `sounds/footstep.wav` is, in frames: what tells its plays.
    pub clip_frames: usize,
}

/// What a frame heard and fired.
#[derive(Debug, Default, Clone)]
pub struct Frame {
    /// The footsteps played, as `(volume, looping)`.
    pub steps: Vec<(f32, bool)>,
    /// The footfall events the frame's clips fired: 0 left, 1 right.
    pub footfalls: Vec<usize>,
    /// Each foot's sole height, left then right.
    pub soles: [f32; 2],
    /// Whether the player's last move ended on a floor.
    pub grounded: bool,
}

impl Yard {
    /// The courtyard open, its player spawned (the game does so on its
    /// first turn), what it has played so far dropped.
    pub fn open() -> Self {
        let (sender, commands) = channel();
        let app = session::app().with_audio(Audio::feeding(sender));
        let mut session = session::open(app, 640, 360);
        session.step(1, session::FRAME);
        let world = session.world();
        let shins = [
            session::named(world, "ShinL"),
            session::named(world, "ShinR"),
        ];
        let player = session::named(world, "Player");
        let clip_frames = fanalor_audio::decode(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sounds/footstep.wav"),
        )
        .expect("the footstep decodes")
        .frames();
        let yard = Self {
            session,
            commands,
            player,
            shins,
            clip_frames,
        };
        yard.commands.try_iter().for_each(drop);
        yard
    }

    /// The player's component, to read or to tune.
    pub fn player(&mut self) -> &mut Player {
        self.session
            .world_mut()
            .get_mut::<Player>(self.player)
            .expect("the player")
    }

    /// One frame stepped, and what it heard and fired.
    pub fn frame(&mut self) -> Frame {
        self.session.step(1, session::FRAME);
        let clip_frames = self.clip_frames;
        let steps = self
            .commands
            .try_iter()
            .filter_map(|command| match command {
                Command::Play { clip, params, .. } if clip.frames() == clip_frames => {
                    Some((params.volume, params.looping))
                }
                _ => None,
            })
            .collect();
        // What this frame's clips fired: the next tick's.
        let footfalls = self
            .session
            .clip_events()
            .iter()
            .filter(|event| event.name == "footfall")
            .map(|event| usize::from(event.arg == "right"))
            .collect();
        let world = self.session.world();
        Frame {
            steps,
            footfalls,
            soles: [
                sole(world, self.shins[0], 1.0),
                sole(world, self.shins[1], -1.0),
            ],
            grounded: self.player().grounded,
        }
    }

    /// `count` frames, each stepped and read.
    pub fn frames(&mut self, count: usize) -> Vec<Frame> {
        (0..count).map(|_| self.frame()).collect()
    }
}

/// How high the sole under `shin` is in the world: the lowest corner of
/// its foot block, given in the shin's own space (the generator's block,
/// `tests/assets/character.rs`, less the shin's bind place: `side` is +1
/// for the left, which is at +X, −1 for the right).
pub fn sole(world: &World, shin: Entity, side: f32) -> f32 {
    let at = world_matrix_3d(world, shin);
    let mut lowest = f32::INFINITY;
    for x in [0.02, 0.16] {
        for y in [0.0, 0.07] {
            for z in [-0.08, 0.15] {
                let corner = Vec3::new(side * (x - 0.09), y - 0.48, z);
                lowest = lowest.min(at.transform_point3(corner).y);
            }
        }
    }
    lowest
}

/// The frames, among `frames`, in which a footstep was heard.
pub fn heard_in(frames: &[Frame]) -> Vec<usize> {
    frames
        .iter()
        .enumerate()
        .flat_map(|(n, frame)| std::iter::repeat_n(n, frame.steps.len()))
        .collect()
}
