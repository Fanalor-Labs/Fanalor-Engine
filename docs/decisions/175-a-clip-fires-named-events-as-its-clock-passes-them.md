# A clip fires named events as its clock passes them (stage 175)

A clip says when something happens in it — a foot comes down, a swing
lands — and the game hears it once, at whatever frame rate it runs, at the
weight the clip has in whatever blend it is in. Footsteps are the common
case, so an event can carry its own sound. Shared by both dimensions: an
event is a time on a clip's clock, whichever dimension the clip moves.

## Prior art

- **Unity**: an Animation Event on a clip names a function on the
  animated object's scripts, with one parameter (float, int, string,
  object, or an `AnimationEvent` with all of them). An imported clip's
  events live in its import settings.
- **Unreal**: AnimNotifies (a point) and Notify States (begin, tick,
  end); built-in notifies that play a sound or an effect; a trigger weight
  threshold (0.00001 by default: any blend fires); in a sync group, the
  followers are silent unless "Trigger on Follower"; "Trigger on Dedicated
  Server".
- **Godot**: method-call and audio tracks in an `AnimationPlayer`.
- **Bevy**: `AnimationClip::add_event(time, event)` triggers an observer
  on the player's entity, and `add_event_to_target` on a target's.

## Chosen

Point events, as Unity's and Bevy's are: named, with one string argument.
Blending follows Unreal: a weight threshold, and only the leader of a
synced set fires, so a walk/run mix does not step twice. The leader is
the heaviest clip *that has events*, not Unreal's heaviest member, so an
idle that says nothing cannot silence a walk mixed under it. A sound is
built in, as Godot's audio track and Unreal's sound notify are, because
footsteps are the common case and the core already plays a one-shot at an
entity (`TickAudio::play_at`, stage 160).

- **Data** (`fanalor-assets`, `models/clip_event.rs`, beside the import
  settings that hold a model's):
  - `ClipEvent { time, name, arg, sound: Option<ClipSound>, target,
    min_weight }`.
  - `ClipSound { clip, volume, range, bus }`. `bus` goes beyond the spec:
    the courtyard's footsteps are on its `sfx` bus, as every
    `AudioSource` can be. Empty is the master.
  - `target` is the entity the sound plays at, by path under the player,
    as tracks name theirs. Empty is the player itself.
  - Plain data, re-exported by `fanalor-scene`. The assets crate does not
    know the scene crate, so there is no cycle.
  - Every field is `#[serde(default)]`, and the ones at their default are
    left out when written. A file without events reads as before:
    `cargo xtask migrate --check` is clean, and no format version moves.
- **Where events live**:
  - `AnimationClip::events`, for a `.anim.ron`.
  - `ModelImport::events: BTreeMap<String, Vec<ClipEvent>>` for a
    model's clips, keyed by the name the settings call each animation
    (`AnimationLabel::setting_name`, as `looping` is). This is Unity's
    place: the clip is its exporter's and its events are the game's.
  - A name the model lacks is said once, as the file's other warnings
    are.
  - `ClipEvent::checked` (from `AnimationClip::checked`) drops an event
    at a time that is not finite, sets a threshold, volume or range that
    is not a number to its default, and sorts the events by time. It says
    all of this in one warning.
- **Crossing** (`keyframes/crossing.rs`):
  - The clocks (`clock.rs`, `synced.rs`) answer `Moved { from, to }`
    where they used to answer a bool. `to` is `from + delta × speed`,
    before the wrap or the clamp.
  - Forward play fires `(from, to]`. A wrap fires the end's events, then
    the start's. One move over several loops fires every crossing of its
    first and last loops, and of the whole loops between at most
    `MAX_WHOLE_CROSSINGS` (1000) events' worth: `1000 / events` loops. So
    a huge delta allocates at most `1000 + 2 × events` crossings, however
    long the move (400 events and a 10⁶-length move: 1200).
  - A clock's first move since it started fires the events where it
    starts too, so a clip started from 0 fires its events at 0.
    `AnimationPlayer::past_start` (never saved) says the move has
    happened; `restart` and starting a clip clear it, and `seek` sets it,
    so a clip seeked to an event's time — 0 or any other — does not fire
    it on the next move: the clock did not cross it.
  - Backwards play fires `[to, from)` in reverse order.
  - A clock that did not move fires nothing: a pause, a `seek`, the
    editor's scrub (which samples and never advances).
  - It is exact across frames. A frame ends at the float the clock
    stored, wrapped by the same `rem_euclid`, and the next starts there
    with the other half of the same comparison. So an event on a frame's
    boundary fires in exactly one of the two, at 1/60, 1/144 and 1/30 s
    alike.
- **Weights** (`keyframes/firing.rs`): each crossing also carries how far
  through the frame's move it is. Its weight is the product of three
  factors, and it fires when that product is above `min_weight` (default
  0, so any share fires; Unreal's threshold):
  - The fade weight: the incoming clip's share, or the outgoing clip's
    remainder, *at that fraction of the frame*
    (the private `Fade::weight_at(elapsed + fraction × delta)`, which
    `CrossFade` uses for its own weight). An event at the
    middle of a 0.2 s fade weighs 0.500 at 60 Hz and at 144 Hz.
    Read at the frame's end instead, it would be off by up to a frame's
    share of the fade (8 % at 60 Hz).
  - The synced share: the leader's weight over the set's total. Only
    the leader fires: the heaviest clip with events, among the clips that
    weigh more than 0 and are not empty. A tie goes to the first. Its
    events are crossed on the set's normalized phase.
    - First built as Unreal's heaviest member, and then the courtyard
      went silent at a slow walk: under 1 m/s its `Blend1D` gives the
      Idle (no events) most of the weight. With the leader among the
      clips with events, a walk at 0.2 under an idle fires at 0.2, so
      `min_weight` still gates it, and Unreal's case (a walk/run mix,
      both with events) is unchanged.
    - A leader that changes as the speed crosses the middle between two
      gaits hands the firing from one phase to the other. The phases are
      the set's normalized phase, so this is seamless as long as the two
      clips put their events at the same phases — the courtyard's do.
  - The layer's effective weight.
- **Delivery**:
  - `keyframes::advance_firing(world, clips, delta, &mut FiredEvents)` is
    `advance` with the crossings handed out. `advance` itself drops them,
    for callers with no use for them, such as the benchmarks.
  - `FiredEvents` holds a `ClipEventFired { player, clip, name, arg,
    weight }` per event, and a `ClipSoundDue` per sound, its target
    resolved under the player after the poses are written, so the sound
    is where the foot is drawn.
  - Clips advance after the tick (`app/animation.rs`), so the core keeps
    the list and hands it to the *next* frame's per-frame tick,
    `Tick::clip_events`, then clears it. The fixed tick gets none, so each
    event reaches exactly one tick. `Headless::clip_events` reads the same
    list. While the simulation is off, clips do not advance, so nothing
    fires.
  - The core plays each sound as it fires (`app/clip_events.rs`), at its
    target, through the same one-shot path `TickAudio::play_at` uses, on
    its bus.
  - A target that is not found plays at the player, said once. A sound
    naming no file plays nothing, said once per clip.
  - This runs wherever clips advance. A server's are not sent: a game
    that wants them on clients reads `tick.net`.
- **Editor**:
  - The Timeline gets an events lane under its ruler
    (`panels/timeline/events.rs`). **add** puts one at the playhead, a
    click opens a popup (`event_popup.rs`) with its name, argument, time
    and minimum weight, a drag moves it, and a right click or the popup's
    Delete removes it.
  - A `.anim.ron`'s events are in its clip's own undo history: one entry
    per gesture, since the snapshot compares the whole clip.
  - A model's clip stays read-only except for its events. They go into
    the store at once, so they fire as edited, and into the model's
    import settings once the edit settles (`timeline/import_events.rs`,
    through `ModelClips::setting_name`).
  - Those edits have an undo history of their own: `ClipHistory` is
    generic over what it snapshots, and a model's clip keeps one of its
    `Vec<ClipEvent>`, one entry per gesture. Undo and Redo set the events
    back in the store and write the import settings again, as an edit
    does. A save of the import settings in the inspector is still not an
    undo entry (144); the Timeline's edits are its own, so they are.
  - Settings that will not read are not written over.
  - The inspector's import settings draft would have saved its stale
    `events` over the Timeline's. When the file changes under it, the
    draft takes the file's events (and says nothing: they are not its
    edits); Save writes the draft with the file's events in it, when the
    file reads.
- **Courtyard**:
  - `footsteps.rs`'s stride arithmetic, the `Footsteps` component and
    the player's `Feet` entity are gone.
  - The asset generator puts a `footfall` event on `Walk` and `Run` at
    each foot's **mid-stance**: the key where its thigh passes upright
    going back. The spec said "lowest point"; the first build used it
    (forward kinematics on a 1 ms grid, the lowest corner of each sole)
    and the review found two faults in it:
    - The walk's swinging toe brushes the floor as low as its planted
      heel, so its "lowest point" is not reliably the foot that is down.
    - Walk's and Run's lowest points fall at different phases (0.34 and
      0.84, against 0.122 and 0.422 over 0.6 s: 0.20 and 0.70). At about
      3.5 m/s the leader flips between them, and the flip doubled or
      skipped a step: gaps of 7 to 42 frames where 24 is the half cycle.
    Mid-stance is the same phase in both gaits (0.25 and 0.75), the foot
    is down, and it is the lower foot, within 2 cm of its lowest.
  - Each event plays `footstep.wav` at its shin (volume 0.6, range 15,
    on `sfx`).
  - `character.gltf.import.ron` holds the events: Walk left 0.25, right
    0.75; Run left 0.15, right 0.45.
  - **No steps in the air.** The events fired whatever the body did, so
    a fall walked. The smaller of the two fixes: `Player::grounded`
    (replicated, set in `walk` from `CharacterBody3D::is_on_floor`), and
    `Player::shown_velocity` is zero off the floor, so the `Blend1D`
    shows the Idle, which has no events. Gating the sound instead would
    have kept a walk cycle running in the air, which is wrong to see
    too, and the animator has no airborne state for a jump clip yet.

## Measured

- `keyframes/tests/events.rs`:
  - A 1 s loop with events at 0.25 and 0.75, run 10 s, gives exactly 20
    events at 1/60, 1/144 and 1/30 s (600, 1440 and 300 frames). Each
    fires in the frame whose bracket holds it.
  - One 3.5 s advance gives four at 0.25 and three at 0.75. A 0.1 s step
    from 0.95 fires the event at 0 once.
  - Speed −1 fires them in reverse. Paused or seeked, nothing fires. A
    clip seeked to an event's exact time (0.25, then 0.0) fires nothing
    on the next 0.1 s step either; restarted, it fires the event at 0.
  - 400 events and a move of 10⁶ lengths: exactly 1200 crossings.
  - The crossfade weight is 0.5 ± 1e-3 at 60 and 144 Hz. With
    `min_weight` 0.6, nothing fires.
  - A synced walk/run at 0.3/0.7 gives Run's footfalls only: 20 in 432
    frames, weight 0.7. Mutated to the lightest, it fails.
  - A 2 s idle without events at 0.8 and a walk at 0.2 give the walk's:
    20 in 1080 frames, weight 0.2; the walk at 0, none.
  - A layer's events weigh its weight.
  - A clip file round-trips its events, and an event at a time that is
    not finite is dropped with one warning.
- `fanalor-core/tests/clip_events.rs`: 600 frames give 20 events in the
  per-frame ticks and 0 in the fixed ones, and none with the simulation
  off. A sound plays at its target the frame it crosses. A missing target
  is said once. With a listener at the origin and the target 5 m along
  +X, a sound of volume 0.5 and range 10 is heard at 0.125 ± 1e-3,
  panned right (> 0.9); with a target that is missing, at the player:
  0.5, centred.
- Editor: an event added, dragged and named is one undo entry, undone
  whole; on a model's clip, the undo writes the import settings back. An
  inspector Save after the Timeline added events keeps them.
- `games/courtyard/tests/footsteps.rs`: 10 s walking gives 20 footsteps
  (18 steady) and 10 s running gives 33 (30 steady). Each steady step is
  on the lower foot, within 3 cm of its lowest world point, ±1 frame, and
  no "no entity … under the player" warning is logged.
  - `TODAY = [19, 32]` is the stride arithmetic's count: the base commit
    (`ef29d2a`) with its `src/footsteps.rs`, in the same scenario — a
    second standing, ten walking, two stopping, ten running — counting
    the footstep plays the mixer was sent in each ten seconds. The test
    allows ±1.
- `games/courtyard/tests/footsteps_speeds.rs`:
  - 0.5 m/s, where the Idle has most of the weight: 12 footsteps in 10 s,
    alternating feet; 0 m/s: none.
  - 3.5 ± 0.1 m/s for 10 s, the leader flipping: 25 footsteps, every gap
    23 to 25 frames (the half cycle is 24; ±15 % allowed). With the old
    lowest-point events the gaps were 31, 24, 18, 23, 24, 7, 24, 42, … and
    the test fails.
  - Dropped from 6 m: 65 frames off the floor, 0 steps there, 6 after it
    lands. With the walk shown in the air, 4 steps there, and the test
    fails.
- Benchmarks, release build, both in one run (4 CPUs, other builds
  running): 1000 players, each a one-track clip with a child, started at
  a different time so that each 1/60 s frame crosses about 67 events, every
  one with a sound resolved under its player.
  - `keyframes/events-4` takes 279.9 µs a frame, against 237.6 µs for
    `keyframes/events-0`: a ratio of 1.18.
  - That ratio is under the suite's 30 % threshold. Both benchmarks are
    registered at 30 %.
  - After the review fixes, in the runs below: 223.8 µs against 176.1 µs
    (medians; 1.27), 195.1 against 166.6 (minimums; 1.17).
- The existing `keyframes/*` benchmarks, before (the base, `ef29d2a`) and
  after (this stage with its review fixes), on the same machine, release
  builds, six runs of each interleaved (base, head, base, …). The machine
  was shared with other builds (load 12 to 15 on 4 CPUs), so single runs
  moved by up to 25 %; the minimums are the steadier figure. Time a
  call or a frame, median of six (minimum):

  | Benchmark | Before | After | After / before |
  | --- | --- | --- | --- |
  | `sample/24-tracks` | 0.404 µs (0.380) | 0.437 µs (0.420) | 1.08 (1.11) |
  | `blend/3x24` | 1.018 µs (1.011) | 1.010 µs (0.953) | 0.99 (0.94) |
  | `blend/3x24-3d` | 1.480 µs (1.473) | 1.484 µs (1.459) | 1.00 (0.99) |
  | `advance/100-playing-3d` | 145.2 µs (142.8) | 144.2 µs (142.0) | 0.99 (0.99) |
  | `advance/100-crossfading-3d` | 303.1 µs (296.1) | 329.4 µs (289.6) | 1.09 (0.98) |
  | `advance/100-playing` | 127.1 µs (119.4) | 123.6 µs (120.6) | 0.97 (1.01) |
  | `advance/100-blending-3` | 298.9 µs (296.2) | 379.2 µs (304.0) | 1.27 (1.03) |
  | `advance/100-layered` | 701.3 µs (679.7) | 717.3 µs (680.8) | 1.02 (1.00) |
  | `advance/100-crossfading` | 235.0 µs (233.0) | 239.8 µs (223.7) | 1.02 (0.96) |

  - Every `advance` minimum is within 3 % of before: a clip without
    events pays a check of an empty list per clock moved.
  - `sample/24-tracks` is the one steady change, 8 to 11 % on 0.4 µs.
    Sampling's code did not change (`AnimationClip::sample` reads no
    event); the clip is a `Vec` larger, so this is code and data layout
    in a sub-microsecond loop. It is under the 30 % threshold.
  - `blending-3`'s median is one loaded run's outlier; its minimum is
    1.03.

## Not yet

- **Notify states** (begin, tick, end over a span): only points.
- **Typed arguments**: one string. A game parses its own.
- **Effects built in**: only a sound. A particle burst at an event is the
  game's, from `tick.clip_events`.
- **A synced follower's events** ("Trigger on Follower"): only the
  heaviest clip with events fires.
- **An event at 0 on a clip crossfading in** weighs 0 there, the fade's
  start, so it does not fire. The guide says so: put it a little after
  the start, or cut.
- **An airborne state**: the courtyard stands off the floor rather than
  play a jump or fall clip; an animator state for it comes with a clip.
- **For 173b's `#[non_exhaustive]` list**: `ClipEventFired`, `FiredEvents`
  and `ClipSoundDue` (doc-hidden plumbing between the scene crate and the
  core) are public structs added here.
- **An outgoing clip's events in a fade's last frame**: on the frame a
  fade completes, the outgoing clock does not run, so an event it would
  cross in that partial frame does not fire. Its weight there is under
  one frame's share.
- **An active ragdoll's owner firing none** is 177a's, when ragdolls land.
  **Done in stage 177a**: a player on an active ragdoll's owner or under
  it fires none while the parts drive it (`ragdoll3d::held::quiet`).
- **Replicated events**: a server's events are its own.
- **The sound and target in the editor's popup**: shown, edited in the
  file. A sound picker comes with a second caller.
- **The bridge (MCP)** has no command for events, and `docs/MCP.md` is
  unchanged.
