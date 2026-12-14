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
synced set fires, so a walk/run mix does not step twice. A sound is built
in, as Godot's audio track and Unreal's sound notify are, because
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
    the start's. One move over several loops fires every crossing, up to
    `MAX_LOOPS` (1000) a frame.
  - A clock's first move (`played == 0`) fires the events where it starts
    too, so a clip started from 0 fires its events at 0.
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
    (`CrossFade::weight_at(elapsed + fraction × delta)`). An event at the
    middle of a 0.2 s fade weighs 0.500 at 60 Hz and at 144 Hz.
    Read at the frame's end instead, it would be off by up to a frame's
    share of the fade (8 % at 60 Hz).
  - The synced share: the heaviest clip's weight over the set's total.
    Only that clip fires, Unreal's leader. A tie goes to the first. Its
    events are crossed on the set's normalized phase.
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
    through `ModelClips::setting_name`). As a save of the import settings
    is not an undo entry (144), neither is this.
  - Settings that will not read are not written over.
- **Courtyard**:
  - `footsteps.rs`'s stride arithmetic, the `Footsteps` component and
    the player's `Feet` entity are gone.
  - The asset generator puts a `footfall` event on `Walk` and `Run` at
    each foot's lowest point. That point is found by forward kinematics
    on a 1 ms grid: the lowest corner of each sole.
  - Each event plays `footstep.wav` at its shin (volume 0.6, range 15,
    on `sfx`).
  - `character.gltf.import.ron` holds the events: Walk right 0.34, left
    0.84; Run left 0.122, right 0.422.

## Measured

- `keyframes/tests/events.rs`:
  - A 1 s loop with events at 0.25 and 0.75, run 10 s, gives exactly 20
    events at 1/60, 1/144 and 1/30 s (600, 1440 and 300 frames). Each
    fires in the frame whose bracket holds it.
  - One 3.5 s advance gives four at 0.25 and three at 0.75. A 0.1 s step
    from 0.95 fires the event at 0 once.
  - Speed −1 fires them in reverse. Paused or seeked, nothing fires.
  - The crossfade weight is 0.5 ± 1e-3 at 60 and 144 Hz. With
    `min_weight` 0.6, nothing fires.
  - A synced walk/run at 0.3/0.7 gives Run's footfalls only: 20 in 432
    frames, weight 0.7.
  - A layer's events weigh its weight.
  - A clip file round-trips its events, and an event at a time that is
    not finite is dropped with one warning.
- `fanalor-core/tests/clip_events.rs`: 600 frames give 20 events in the
  per-frame ticks and 0 in the fixed ones, and none with the simulation
  off. A sound plays at its target the frame it crosses. A missing target
  is said once.
- `games/courtyard/tests/footsteps.rs`: 10 s walking gives 20 footsteps
  and 10 s running gives 32. The stride arithmetic, measured the same way
  before it went, gave 19 and 32. Each steady step is within one frame of
  its foot's lowest world point.
- Benchmarks, release build, both in one run (4 CPUs, other builds
  running): 1000 players, each a one-track clip with a child, started at
  a different time so that each 1/60 s frame crosses about 67 events, every
  one with a sound resolved under its player.
  - `keyframes/events-4` takes 279.9 µs a frame, against 237.6 µs for
    `keyframes/events-0`: a ratio of 1.18.
  - That ratio is under the suite's 30 % threshold. Both benchmarks are
    registered at 30 %.

## Not yet

- **Notify states** (begin, tick, end over a span): only points.
- **Typed arguments**: one string. A game parses its own.
- **Effects built in**: only a sound. A particle burst at an event is the
  game's, from `tick.clip_events`.
- **A synced follower's events** ("Trigger on Follower"): only the
  heaviest clip fires.
- **An outgoing clip's events in a fade's last frame**: on the frame a
  fade completes, the outgoing clock does not run, so an event it would
  cross in that partial frame does not fire. Its weight there is under
  one frame's share.
- **An active ragdoll's owner firing none** is 177a's, when ragdolls land.
- **Replicated events**: a server's events are its own.
- **The sound and target in the editor's popup**: shown, edited in the
  file. A sound picker comes with a second caller.
- **The bridge (MCP)** has no command for events, and `docs/MCP.md` is
  unchanged.
