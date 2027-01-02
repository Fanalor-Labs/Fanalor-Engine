//! What a game is handed when the loop gives it a turn.
//!
//! The editor gets [`UiFrame`](super::UiFrame); a game gets this. Both exist
//! for the same reason: the callback needs several of `App`'s fields at once,
//! and handing out `&mut App` would make every field of the platform layer
//! part of the engine's public surface.
//!
//! There is one context type for both hooks. Unity's `Update` and
//! `FixedUpdate` take no arguments and read `Time.deltaTime` or
//! `Time.fixedDeltaTime`; Godot's `_process(delta)` and
//! `_physics_process(delta)` take the one that applies. The second shape is
//! the better one — a tick that is told its own step cannot read the wrong
//! clock — and once `delta` is a field, the two hooks want exactly the same
//! things and a second type would differ only in its name.

use fanalor_ecs::{Entity, World};
use fanalor_physics2d::{CollisionEvent2D, Contact2D, JointBroken2D};
use fanalor_physics3d::{CollisionEvent3D, JointBroken3D, PhysicsWorld3D};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{ClipEventFired, ComponentRegistry, Prefabs};

use crate::app::tick_audio::TickAudio;
use crate::app::App;
use crate::game::Turn;
use crate::input::{ActionMap, Input};

/// A game's turn at the world.
///
/// Fields rather than accessors: this is a bag of borrows with no invariant to
/// protect, and a game reaching for `tick.world` should not have to go through
/// a method that does nothing.
pub struct Tick<'a> {
    /// The scene, to read and to change. Spawning and despawning are both fine
    /// here; nothing downstream in the frame holds an entity across the call.
    pub world: &'a mut World,
    /// Keyboard and mouse for this frame.
    ///
    /// Edge-triggered reads — [`Input::was_key_pressed`] and its relatives —
    /// are per *frame*, not per fixed step. A fixed tick that runs twice in
    /// one frame therefore sees the same press twice, and one that runs zero
    /// times misses it. Unity's manual says the same thing about reading input
    /// in `FixedUpdate`: hold-state belongs in the fixed tick, edges belong in
    /// the per-frame one.
    pub input: &'a Input,
    /// Seconds this tick covers: the frame's delta in the per-frame hook, the
    /// fixed step in the fixed one.
    pub delta: f32,
    /// The world's gravity, in world units per second squared: what the
    /// physics step pulls bodies by ([`App::gravity`]), for a game moving a
    /// character itself to fall by the same. Godot's `get_gravity()`.
    pub gravity: Vec2,
    /// The 3D world's gravity, in metres per second squared
    /// ([`App::gravity_3d`]): what a `CharacterBody3D` adds to its velocity
    /// before `move_and_slide`.
    pub gravity_3d: Vec3,
    /// The 3D world as the last step left it: what `query3d`'s rays, casts
    /// and overlaps and `move_and_slide` look through, beside
    /// [`world`](Self::world).
    pub physics_3d: &'a PhysicsWorld3D,
    /// What the last physics step found overlapping.
    ///
    /// State, not a stream: the same resting contact is here on every step it
    /// lasts. Empty until something steps, and sensors are never in it.
    pub contacts: &'a [Contact2D],
    /// What began and ended touching, sensors included.
    ///
    /// A stream, unlike [`Tick::contacts`]: each hook is handed every event
    /// exactly once. The fixed hook gets the step it is about to follow's
    /// predecessor; the per-frame hook gets everything since its last turn,
    /// however many steps that was. Neither can miss a pickup, and neither can
    /// take it twice.
    ///
    /// `a` is always the lower entity of the pair, so
    /// [`CollisionEvent2D::other`] is how a game asks what *it* touched.
    pub events: &'a [CollisionEvent2D],
    /// What began and ended touching in the 3D world, sensors included,
    /// handed out as [`Tick::events`] are: each once, to each hook. A side
    /// is a body — however many colliders of its compound touch — a static
    /// collider, or a sensor, which is always its own side.
    pub events_3d: &'a [CollisionEvent3D],
    /// The joints that broke under their `break_force` or `break_torque`,
    /// handed out as [`Tick::events`] are: each once, to each hook. The
    /// `Joint2D` is already gone from the entity.
    pub broken_joints: &'a [JointBroken2D],
    /// The 3D joints that broke under their `break_force` or
    /// `break_torque`, handed out as [`Tick::events`] are. The `Joint3D` is
    /// already gone from the entity.
    pub broken_joints_3d: &'a [JointBroken3D],
    /// The events the last frame's clips fired as their clocks passed them
    /// ([`ClipEvent`](fanalor_scene::ClipEvent)): a footfall, a hit.
    ///
    /// Clips advance after the tick, so the per-frame hook reads what the
    /// frame before it fired, each event exactly once; the fixed hook is
    /// handed none. Wherever clips advance — a server too: a game that wants
    /// an event on one side only checks [`net`](Self::net). Their sounds
    /// are already playing, at their targets.
    ///
    /// An event's `player` may be gone by now — despawned since its clip
    /// fired (a scene change, a replicated removal) or earlier in this
    /// tick — so look it up (`world.get`) rather than assume it is there.
    pub clip_events: &'a [ClipEventFired],
    /// What the mouse and the fingers did to [`Pickable`]s in the 3D world
    /// this frame: entered, exited, pressed, released, clicked — each
    /// once, to the per-frame hook; the fixed hook is handed none. The
    /// rays are cast before the tick, through the 3D camera drawn under
    /// each pointer, after the HUD took what it takes; none while paused.
    ///
    /// [`Pickable`]: fanalor_scene::Pickable
    pub pointer_events_3d: &'a [crate::PointerEvent3D],
    /// The pointers over the 3D world: what each is over now
    /// ([`hovered`](crate::Pointer3D::hovered)), and what their rays meet
    /// ([`set_filter`](crate::Pointer3D::set_filter)).
    pub pointer_3d: &'a mut crate::Pointer3D,
    /// The sound, for the one-shot a tick is usually reacting with.
    ///
    /// A field like the rest, but not a bare `&mut Audio`: playing takes a
    /// handle, and resolving one takes the store — see [`TickAudio`].
    pub audio: TickAudio<'a>,
    /// The game's input map, to rebind from — "press a key for jump" is
    /// [`Input::pressed_binding`] into [`ActionMap::rebind`]. A change is
    /// read from the next frame on; [`save_controls`](Self::save_controls)
    /// keeps it for the player's next run, on every platform.
    pub actions: &'a mut ActionMap,
    /// The game's save slots. Reads and writes happen on the spot: a save is
    /// a small file, and a game saving at a checkpoint wants it written
    /// before anything else can go wrong.
    pub saves: &'a crate::saves::Saves,
    /// The current language and its strings: switch it with
    /// `set_language`, read a string built in code with `text`. Texts
    /// naming a key are drawn in it this very frame, whichever hook asked.
    pub locale: &'a mut fanalor_scene::Locale,
    /// Properties moving to values over time: start one with
    /// [`tween`](Self::tween), chain with `tweens.then`, ask
    /// `tweens.finished(id)`.
    pub tweens: &'a mut fanalor_scene::Tweens,
    /// Moments to come: [`after`](Self::after) and [`every`](Self::every)
    /// make them, `timers.fired(id)` says when one came.
    pub timers: &'a mut fanalor_scene::Timers,
    /// The screen-space controls: what was clicked, changed or submitted
    /// this frame, what is hovered and focused, and where to move the
    /// focus.
    pub ui: &'a mut fanalor_scene::UiControls,
    /// The network session: host or join one, send to peers, read what
    /// they sent and who came and went this frame — see [`Net`].
    ///
    /// [`Net`]: super::Net
    pub net: &'a mut super::Net,
    /// The window: fullscreen, its size, vsync and the monitors' modes,
    /// read as the loop last saw them and changed from the next frame on.
    pub window: &'a mut crate::window::GameWindow,
    /// How good the 3D picture is: the level the player picked, read and set
    /// as the game runs.
    pub graphics: &'a mut crate::Graphics,
    /// The clipboard: copy an invitation, or paste one from a button. A
    /// `UiTextField` copies, cuts and pastes on it by the system's keys on
    /// its own.
    pub clipboard: &'a mut crate::Clipboard,
    /// Reached through [`Tick::measure_text`].
    pub(super) measuring: super::measure_text::Measuring<'a>,
    /// Reached through [`Tick::quit`]: asked, never taken back.
    pub(super) quit: &'a mut super::quit::QuitRequest,
    /// Read through [`Tick::close_requested`].
    pub(super) last_frame: bool,
    /// The actions as the game ships them, which a save keeps the
    /// difference from.
    pub(super) default_actions: &'a ActionMap,
    // Reached through `Tick::prefab` and `Tick::spawn`, which keep the
    // three in step: a spawn that was not queued would never be resolved.
    pub(super) scenes: &'a mut super::scenes::Scenes,
    pub(super) prefabs: &'a mut Prefabs,
    pub(super) registry: &'a ComponentRegistry,
    pub(super) spawned: &'a mut Vec<Entity>,
    /// Reached through [`Tick::decal`].
    pub(super) decal_limit: super::tick_decals::DecalLimit,
}

/// A hook the game installs on the loop.
pub(super) type TickFn = Box<dyn FnMut(&mut Tick<'_>)>;

impl App {
    /// Runs the per-frame tick, if there is one and the world is live.
    ///
    /// Gated on the simulation switch for the same reason physics is: while an
    /// editor is authoring, a game's logic moving the entity being placed is
    /// the scene editing itself. Unity draws the line in the same place —
    /// scripts run in play mode, and `[ExecuteInEditMode]` is the opt-in
    /// exception rather than the rule.
    ///
    /// But for the last frame of a game that was running: paused when its
    /// window closes, it is told all the same, in a turn of no time.
    pub(super) fn run_update(&mut self, delta: f32) {
        if self.simulation.is_running() {
            self.take_turn(Turn::Frame, delta);
        } else if self.closing.is_last_frame() {
            self.take_turn(Turn::Frame, 0.0);
        }
    }

    /// Runs the fixed tick, if there is one. Called before each step.
    ///
    /// Not gated on the switch: the caller is the step loop, and a step that
    /// runs — including the single one an editor's Step button asks for while
    /// paused — is a step the game's logic belongs in front of. "Advance the
    /// world by one step" has to mean the whole world.
    pub(super) fn run_fixed_update(&mut self, delta: f32) {
        self.take_turn(Turn::Fixed, delta);
    }

    /// Runs the game's late turn, while the world is live: after the clips,
    /// the steps and the pose blend, before 3D IK and the camera rigs
    /// ([`Game::late_update`](crate::Game::late_update)), after the hook
    /// [`App::with_late_update`] installed.
    pub(super) fn run_late_update(&mut self, delta: f32) {
        if !self.simulation.is_running() {
            return;
        }
        self.take_turn(Turn::Late, delta);
    }

    /// One turn: the hook installed for it, then the game's.
    ///
    /// Both are taken out of the app while they run, so the tick can borrow
    /// every other field, and put back after.
    fn take_turn(&mut self, turn: Turn, delta: f32) {
        let mut hook = match turn {
            Turn::Frame => self.update.take(),
            Turn::Fixed => self.fixed_update.take(),
            Turn::Late => self.late_update.take(),
        };
        let mut game = self.game.take();
        if hook.is_some() || game.is_some() {
            self.closing.note_tick();
            self.graphics.look_at(&self.world);
            let stores = self.take_text_stores();
            type Handed<'h> = (
                &'h [CollisionEvent2D],
                &'h [JointBroken2D],
                &'h [CollisionEvent3D],
                &'h [JointBroken3D],
                &'h [ClipEventFired],
                &'h [crate::PointerEvent3D],
            );
            let (
                events,
                broken_joints,
                events_3d,
                broken_joints_3d,
                clip_events,
                pointer_events_3d,
            ): Handed<'_> = match turn {
                Turn::Frame => (
                    &self.pending_physics.collisions,
                    &self.pending_physics.broken,
                    &self.pending_physics.collisions_3d,
                    &self.pending_physics.broken_3d,
                    &self.clip_events.fired.events,
                    &self.pointer_events_3d,
                ),
                // The step before this one's: the step this tick precedes
                // has not run, so there is nothing newer to hand it. Clip
                // and pointer events are the per-frame hook's alone.
                Turn::Fixed => (
                    self.physics_world.events(),
                    self.physics_world.broken_joints(),
                    self.physics_world_3d.events(),
                    self.physics_world_3d.broken_joints(),
                    &[],
                    &[],
                ),
                // After the frame's turn was handed them, and before the
                // next frame's: nothing new to hand.
                Turn::Late => (&[], &[], &[], &[], &[], &[]),
            };
            let mut tick = Tick {
                world: &mut self.world,
                input: &self.input,
                actions: &mut self.actions,
                default_actions: &self.default_actions,
                scenes: &mut self.scenes,
                saves: &self.saves,
                locale: &mut self.locale,
                tweens: &mut self.tweens,
                timers: &mut self.timers,
                ui: &mut self.ui_controls,
                net: &mut self.net,
                window: &mut self.game_window,
                graphics: &mut self.graphics,
                clipboard: &mut self.clipboard,
                measuring: super::measure_text::Measuring {
                    stores: &stores,
                    textures: self.textures.as_ref(),
                    scale: self.hud.scale(),
                },
                quit: &mut self.quit,
                last_frame: self.closing.is_last_frame(),
                delta,
                gravity: self.gravity,
                gravity_3d: self.gravity_3d,
                physics_3d: &self.physics_world_3d,
                contacts: self.physics_world.contacts(),
                events,
                events_3d,
                broken_joints,
                broken_joints_3d,
                clip_events,
                pointer_events_3d,
                pointer_3d: &mut self.pointer_3d,
                audio: TickAudio::new(
                    &mut self.audio,
                    self.clips.as_ref(),
                    &mut self.scene_audio.shots,
                ),
                prefabs: super::spawning::prefab_store(
                    &mut self.prefabs,
                    &self.asset_root,
                    &self.registry,
                ),
                registry: &self.registry,
                spawned: &mut self.spawned,
                decal_limit: self.decal_limit,
            };
            if let Some(hook) = hook.as_mut() {
                hook(&mut tick);
            }
            if let Some(game) = game.as_mut() {
                game.take_turn(turn, &mut tick);
            }
            self.put_back_text_stores(stores);
        }
        match turn {
            Turn::Frame => self.update = hook,
            Turn::Fixed => self.fixed_update = hook,
            Turn::Late => self.late_update = hook,
        }
        self.game = game;
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_3d;
#[cfg(test)]
mod tests_late;
