//! One frame's turn of the loop: input, ticks, physics, audio and the
//! network, before the draw.

use super::App;

impl App {
    /// One simulation step, between the events arriving and `Input::end_frame`
    /// wiping the per-frame sets.
    ///
    /// Deliberately empty of camera *navigation*. How a scene is flown around
    /// is the editor's business, not the platform layer's; `fanalor-editor`
    /// does it from the viewport panel. A game reads [`Input`](crate::Input) and moves its
    /// own camera — or authors a [`Camera2D`] into the scene, which the no-UI
    /// draw path frames through.
    ///
    /// [`Camera2D`]: fanalor_scene::Camera2D
    pub(super) fn update(&mut self) {
        // The frame before this one ends here, its draw and present included.
        fanalor_profile::end_frame();
        fanalor_profile::count("entities", self.world.entity_count() as f64);
        let _update = fanalor_profile::scope("update");
        // Before the frame's actions are derived, so a pad press is seen the
        // frame it happened, like a key's.
        if let Some(pads) = self.gamepads.as_mut() {
            pads.poll(&mut self.input);
        }
        // With the devices: a held action reads as a key held this frame.
        self.held_actions.tick(&mut self.input, &self.actions);
        let delta = self.clock.tick();
        self.elapsed += delta.as_secs_f64();
        // The time that really passed, for the sounds out of earshot to keep
        // time with the mixer by: the delta is clamped (d163).
        self.scene_audio.note_wall(self.clock.elapsed());
        self.advance(delta.as_secs_f32());
        // The game view this frame's update read its screen from; the UI
        // frame drawn next names it again, or the game has none.
        self.game_pointer.forget();
        self.reload_changed_assets();
    }

    /// One frame of world time: the game's tick, then the steps it owes.
    ///
    /// Separated from [`App::update`] so a test can hand it a delta instead of
    /// waiting for one.
    ///
    /// **The game's tick runs before the steps, not after.** Unity's order is
    /// the other way round — `FixedUpdate`, then `Update` — which costs a
    /// velocity set from input one step of latency before it is integrated.
    /// Nothing here has to inherit that: input is read at the top of the frame,
    /// so the frame that saw the key is the frame that moves.
    pub(crate) fn advance(&mut self, delta: f32) {
        // How far an automatic exposure adapts when this frame is drawn.
        self.world3d.frame_seconds = delta;
        // First: the starting scene is the world every part of this frame
        // sees, the game's first tick included.
        self.open_requested_scenes();
        // Then its mesh colliders, before what may ask the 3D world: the
        // pointers, a client's replayed ticks and the game's tick.
        self.ready_mesh_colliders();
        // Once per frame, before anything reads an action: the fixed tick
        // below sees the same actions as the per-frame one.
        let input = fanalor_profile::scope("input");
        // The game's screen — what touch zones divide and the cursor is
        // read on — before the actions read them.
        self.set_game_screen();
        // What turns the frame's mouse motion into a look action's rate.
        self.input.set_frame_seconds(delta);
        // Before the zones are given the new fingers: one down on a
        // control is the UI's, not a stick's under it.
        self.give_ui_its_fingers();
        self.input.update_actions(&self.actions);
        // After the fingers have owners, and before the controls update:
        // what the HUD takes is read as the press found it — an open list
        // a click closes, a field it ends the typing of.
        self.sample_pointers_3d();
        // After the actions, which navigate the focus, and before the tick,
        // which reads this frame's clicks.
        self.update_ui_controls(delta);
        // A theme the controls just applied may name skins and fonts.
        self.resolve_restyled();
        drop(input);
        // Before the tick, so it reads this frame's messages and events.
        self.receive_net(delta);
        // Before the tick too, which reads what the server sent: spawned,
        // despawned and changed.
        self.receive_replication();
        // Before the tick, so it reads this frame's finished tweens and
        // fired timers, as it reads this frame's clicks.
        self.step_tweens_and_timers(delta);
        // Last before the tick, which reads its events: after what was
        // despawned since went.
        self.pick_pointers_3d();
        {
            let _tick = fanalor_profile::scope("tick");
            self.run_update(delta);
        }
        // Handed to that tick, or to none while the simulation is off:
        // each clip event reaches one tick at most.
        self.clear_clip_events();
        // After the tick, which may have switched the language or spawned a
        // keyed text, and before the steps' ticks and the late one read any.
        self.localize();
        // Before anything else looks at what the tick made: a spawned sprite
        // is drawn, and a spawned source started, with its handles in place.
        self.resolve_spawned();
        // After the tick, which may have switched a ragdoll on or off, and
        // before the clips and the steps: its parts start where the last
        // frame drew its joints and fall in this frame's steps
        // (`app/ragdolls.rs`).
        self.update_ragdolls(delta);
        // Before the clips pose the joints again: last frame's IK undone
        // where nothing has set the joints since (`app/ik3d.rs`).
        self.put_back_ik_3d();
        // After the tick, so a clip the game just switched to is on screen this
        // frame rather than next.
        {
            let _animation = fanalor_profile::scope("animation");
            self.advance_animations(delta);
        }
        {
            let _particles = fanalor_profile::scope("particles");
            self.advance_particles(delta);
        }
        // Spent, whether or not a game installed a tick to read them. Left to
        // pile up they would grow for the length of the session, and a game
        // that installed its hook later would be handed a backlog.
        self.pending_physics.clear();
        // Every frame, simulating or not: the editor draws and picks against
        // a solid layer's colliders while authoring too, and a layer painted
        // by the tick above must be solid in the step that follows it.
        {
            let _physics = fanalor_profile::scope("physics");
            fanalor_scene::tilemap::sync_colliders(&mut self.world);
            self.step_physics(delta);
        }
        // The fixed tick spawns too, from inside the steps.
        self.resolve_spawned();
        // After every step and every spawn: where the frame draws what the
        // ticks moved, between the last two of them. A spawn has no tick
        // behind it yet and is drawn where it is.
        self.blend_poses();
        // After the blend, before the game's late turn and IK, which skips a
        // ragdolled joint: each is drawn where its part is drawn.
        self.drive_ragdolls();
        // After the blend: the game reads the pose as it is drawn and places
        // its IK targets from it, then 3D IK reaches them — a target a body
        // carries is reached where the body is drawn this frame.
        {
            let _late = fanalor_profile::scope("late tick");
            self.run_late_update(delta);
        }
        // After the frame's last tick, and before anything is drawn: the
        // level one of them may have set.
        self.take_quality();
        // What the late turn spawned, drawn this frame as the tick's is.
        self.resolve_spawned();
        // A language the fixed or the late turn switched to, drawn whole
        // this frame: its strings with its fonts, never one without the
        // other (`Tick::measure_text` has already asked for its fonts).
        self.localize();
        {
            let _ik = fanalor_profile::scope("ik");
            self.solve_ik_3d();
        }
        // After the blend and IK: a rig aims at where its target is drawn this
        // frame, not the last (docs/decisions/152-characters-and-rigs-in-3d.md).
        // A follower is never interpolated, so nothing after moves it.
        {
            let _camera = fanalor_profile::scope("camera rigs");
            self.update_camera_rigs(delta);
        }
        {
            // After the tick and the steps, and for the matching reason: a
            // source the game just spawned or moved is heard from where it
            // is now, by ears on the camera where the rigs left it.
            let _audio = fanalor_profile::scope("audio");
            self.update_audio(delta);
        }
        // Last: a scene change despawns what the ticks and steps were holding,
        // so it waits until they have let go.
        self.apply_scene_requests();
        // After the requests, which may have started a change or a world:
        // what loads over frames gets this frame's budget.
        self.update_loading();
        // After every step: the snapshot is the world as the frame left it,
        // and a remote entity is drawn where the clock says, whatever the
        // physics did to it.
        self.send_replication(delta);
        // What every tick of the frame queued goes out together.
        self.flush_net();
    }

    /// Writes the current language's strings into the keyed texts, and
    /// makes its fonts the ones their glyphs fall back to.
    pub(super) fn localize(&mut self) {
        self.locale.localize(&mut self.world);
        if let Some(fonts) = self.fonts.as_mut() {
            self.locale.apply_fonts(fonts);
        }
    }
}
