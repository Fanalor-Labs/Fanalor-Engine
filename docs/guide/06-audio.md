# 6. Audio

- **`AudioSource`** on an entity plays a clip (WAV, OGG Vorbis, FLAC,
  MP3) — looped or once, at a volume and pitch, panned and attenuated by
  its distance from the **`AudioListener`** (usually on the camera), in
  2D or in 3D (below). Drag a sound file into the viewport to make one;
  the inspector's Play button auditions it.
- **One-shots** from a tick, with no entity: `tick.audio.play(handle)` —
  a coin, a jump. Take the handle from a source already in the scene
  (`AudioSource::clip_handle`) so the path stays in the scene file.
- **One-shots at an entity**: `tick.audio.play_at(tick.world, entity,
  handle, range, params)` — a footstep at a character, a crash at a crate
  (below).
- **Buses** group sounds (`music`, `sfx`, `ui`) so a settings slider can
  turn one down: `tick.audio.set_bus_volume(bus, 0.5,
  Duration::from_millis(300))`, faded over the given time;
  `tick.audio.bus("music")` names one.

In a browser, sound waits for the first key, click or touch: browsers keep
audio off until the player interacts, and the engine resumes it then — for
a touch, as the finger lifts, the moment a browser allows.

## 3D sound

The same two components work in a 3D scene. An `AudioSource` on an entity
with a `Transform3D` is heard by the `AudioListener` on a `Transform3D`
entity — put the listener on the `Camera3D` (or on a child of it) and the
ears turn with the view:

- **Volume** falls with the distance in metres by the same curve as in 2D:
  full at the listener, a quarter half way out, silent at `range`.
- **Pan** comes from the direction the sound is in, seen from the
  listener: straight ahead is centred, due right is hard right, a sound
  30° to the right is half way. A sound behind you stays on its side —
  behind and to the right is heard on the right — since two speakers
  cannot tell front from back. Height counts only through the distance.
- **`range: 0.0`** still means "not positional": music or a UI click on a
  3D entity plays at full volume, centred, wherever the listener is.

Each dimension has its own ears. A 2D source ignores a 3D listener and a
3D source ignores a 2D one, so a scene with a 3D world under a 2D overlay
can carry a listener on each camera. A source with no listener of its
dimension plays unpositioned, and the log says once which listener is
missing. A source or a listener on an entity with no transform at all is
2D, at the origin, as it always was.

In the editor's 3D view, a selected source shows its `range` as a sphere,
and a listener shows an ear icon and an arrow for where it faces. Sound
files drop into the 2D view; in 3D, give an entity an `AudioSource` with
Add Component. Head-related filtering (telling front from back on
headphones) and Doppler are not in 0.5.

## Many sounds at once

The mixer plays 64 voices at a time. A positional `AudioSource` beyond its
`range` is silent, so it holds none: it gives its voice back, keeps time,
and takes one again when the listener comes within range, fading in — a
loop carries on where it would be, a one-shot that ended meanwhile stays
ended. A zone can hold as many fires, forges and streams as it has; only
those in earshot are mixed. Music and other sources of `range: 0.0`
always keep theirs, as does a streamed clip whose file declares no
length.

When more than 64 sounds are in earshot at once, the mixer takes the one
missed least for the newest: one already fading out, then a sound placed
in the world before one heard everywhere, then the quietest, then the
oldest. A new sound that every playing one outranks is not played. The
track `play_music` started is the last voice taken; an `AudioSource` of
`range: 0.0` counts as any sound heard everywhere. A sound a game plays
itself can say how much it matters with
`PlayParams::new().with_priority(200)` (higher is kept longer; the
default is `PlayParams::DEFAULT_PRIORITY`).

## One-shots at an entity

A sound that should come from somewhere without an `AudioSource` of its
own — a footstep, a crate breaking — is played at the entity:

```rust
let step = tick.audio.play_at(tick.world, hero, footstep, 8.0, PlayParams::default());
```

It is heard exactly as an `AudioSource` with that volume and `range`
would be on the entity — by the 2D listener for a `Transform2D` entity,
by the 3D one for a `Transform3D` entity — and it follows the entity
while it plays. Each call is a voice of its own, so steps in quick
succession overlap instead of cutting each other off; to restart a sound
instead, `tick.audio.stop(step)` before playing it again. If the entity
is despawned while its sound plays, the sound finishes where the entity
last was. It plays once: a sound that loops at an entity is an
`AudioSource` on it, which stops when the entity goes. A pitch of zero or
less plays nothing (the log says so once): such a voice would never end.

A quieter, higher step is `PlayParams::new().with_volume(0.6).with_pitch(1.1)`.
From 0.6 the engine's settings, params and options types are built this
way — through their setters, or from `Default` and changed field by
field — never as a `PlayParams { … }` literal: they are
`#[non_exhaustive]`, so a 0.6.x patch can give one a field without
breaking your game.

## Music

A sound file is decoded whole when it loads — right for a coin, megabytes
a minute for music. A long track gets a settings file of its own, a
`*.clip.ron`, named wherever a sound is named (an `AudioSource`'s clip, a
drop on the viewport):

```ron
(version: 1, file: "audio/theme.ogg", stream: true, loop_start: 4.0, loop_end: Some(62.5))
```

`stream: true` decodes it while it plays, a second ahead, instead of
holding it all in memory. `loop_start` and `loop_end` (seconds; `None` is
the end of the file) make a looping track play its intro once, then loop
the part between — seamlessly, with or without streaming. Editing the
`.ogg` or the `.clip.ron` reloads it.

`tick.audio.play_music(handle, Duration::from_secs(2))` makes a clip the
music: looping, on the `music` bus, cross-fading from the last track over
the time given, at equal power so the mix does not dip in the middle.
Naming the track already playing changes nothing, so a tick may name its
area's music every frame. `tick.audio.stop_music(fade)` fades it out.

## Bus effects

The project's buses are in `assets/default.buses.ron` (Window ▸ Project
Settings ▸ Audio buses edits it; it is hot reloaded): each bus's volume and
the effects it runs, first to last, before its volume. Every bus feeds the
master.

```ron
(version: 1, buses: [
    (name: "music", volume: 0.8, effects: [Duck(by: "dialogue", depth: 0.7)]),
    (name: "sfx", effects: [Reverb(room_size: 0.6, mix: 0.25)]),
    (name: "dialogue"),
])
```

The effects are `LowPass(cutoff, q)`, `HighPass(cutoff, q)`,
`Delay(time, feedback, mix)`, `Reverb(room_size, damping, width, mix)` and
`Duck(by, depth, threshold, attack, release)` — the last pulls its bus
down while another bus sounds, the music under a voice line. Times are in
seconds, levels linear; a filter's `cutoff`, a delay's `time` and a duck's
`by` must be given, and the rest have defaults.

A tick moves an effect's numbers as it moves a volume — a low-pass opening
as the player surfaces from water:

```rust
use fanalor_core::effect::Param;

let music = tick.audio.bus("music");
// With `effects: [LowPass(cutoff: 600.0)]` on the bus: its first effect
// (index 0) opens to 18 kHz over a second.
tick.audio.set_bus_param(music, 0, Param::Cutoff, 18_000.0, Duration::from_secs(1));
```

It answers `false` for an effect or a parameter that is not there.
`tick.audio.set_bus_effects(bus, effects)` replaces a bus's chain.
