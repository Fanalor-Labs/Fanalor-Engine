# A sound is heard by the listener of its own dimension, panned in 3D by its direction at equal power (stage 158)

The overview's "3D audio", carried out. `AudioSource` and `AudioListener`
stay one shared component each; what they are placed by decides how they
are heard. 2D's mixing (d046: squared-linear falloff to zero at `range`,
an equal-power pan from the x offset over `range`) is unchanged, and the
mixer, the buses and the one-shots from a tick did not change at all.

- **`fanalor_audio::spatial3d`** (`spatial3d.rs`), `spatial`'s twin and
  the same shape: no state, plain `f32`s, the scene's business left to
  the scene. It takes the source's offset **in the listener's frame**
  (right +X, up +Y, forward −Z). `attenuation(offset, range)` is 2D's
  curve over the 3D distance — full volume at the listener, exactly zero
  at `range`, a quarter half way — so a mixed scene hears a sound fade
  the same way in either dimension. `pan(local, range)` is the unit
  direction's x: the sine of the angle off the listener's median plane.
  The mixer's `PlayParams::gains` turns it into `cos`/`sin` gains, the
  equal-power law d046 chose, so a sound circling the listener does not
  swell across the middle. A range of zero or less is "not positional",
  heard at full volume, centred, as in 2D. A NaN or infinite offset is
  silent and centred. A length is taken after dividing by the largest
  component, so a millimetre's offset keeps its direction and a huge one
  does not overflow into none.
- **Behind is panned by its side, not flipped.** Two speakers carry no
  front/back difference, so a source behind and to the right pans right
  exactly as far as its mirror in front. An azimuth mapped onto the pan
  (−90°..90° as −1..1) runs past ±1 behind the listener and wraps a sound
  behind the right ear to the left one; the sine cannot. Straight ahead,
  behind, above and below are centred; due right is hard right.
- **A source's or a listener's dimension is its placement, one rule for
  both ends** (`audio_listener::heard_in`, over `hierarchy::placed_in`):
  its own transform's, else that of the nearest ancestor carrying one, so
  a source on a grouping node under a character is where the character
  is, and ears on a transformless child of a `Camera3D` are the camera's.
  An entity carrying both (a broken file, warned at load) is 2D, as
  interest placement chose in 134. **With no transform at or above it, a
  source and a listener alike are 2D, at the origin** — how both were
  heard before this stage, so 2D does not change: a root `AudioSource`
  with no `Transform2D` is still heard from the origin by the 2D
  listener, and a root listener with none still hears from there. Music
  that should not move says so with `range: 0.0`, as it always did.
- **A listener per dimension** (`audio_listener::active_in`): the first
  active listener heard in that dimension, ties on the entity index as
  d046 broke them. A scene with both dimensions (a 3D world under a 2D overlay) may hold
  one of each; they hear different sources, so d046's
  "a scene does not hold several sets of ears" still holds per
  dimension. `position()` is the 2D listener's point; `ears_3d()` the 3D
  one's `Ears3D { position, rotation }` — world translation and rotation,
  never scale, so ears on a scaled model still hear metres. A collapsed
  frame faces world −Z (`Transform3D::from_matrix`'s rule); a frame with
  a NaN anywhere, its rotation as much as its position, is at NaN and
  hears silence rather than hearing as if unturned.
- **A place that is not a number is said, not only silent**
  (`fanalor-core` `app/audio/not_finite.rs`), in both dimensions alike:
  an active listener whose frame is not finite is warned about once per
  dimension, and a positional source whose place is not finite once per
  entity, as a mesh whose transform is not finite is (`draw3d/cull.rs`).
  Each latch clears when the place is finite again (a source's also when
  it stops sounding or the world stops), so a second fault is said too.
  A source of range zero is heard wherever it is, so its place is not
  checked.
- **A source never borrows the other dimension's ears.** The spec's
  rule — a 2D source ignores a 3D listener — and its reverse: a 3D
  source with only a 2D listener plays unpositioned. Pixels in a plane
  and metres in a world are not one measure, and a 2D listener has no
  facing to pan a 3D direction against. Godot draws the same line with
  two node types (`AudioStreamPlayer2D` heard by the 2D listener or the
  viewport's canvas, `AudioStreamPlayer3D` by `AudioListener3D` or the
  current `Camera3D`).
- **The ticked pose, both ends** (`fanalor-core` `app/audio/mix.rs`).
  2D audio reads `world_matrix_2d`, the pose the game wrote, not the
  drawn blend (150: "the audio listener rides the true pose"); 3D reads
  `world_matrix_3d` likewise. `update_audio` still runs after the steps,
  the blend and the rigs (152), so ears on a camera are where its rig
  left it. A body between ticks is heard up to a tick from where it is
  drawn — inaudible at a 60 Hz tick.
- **The missing-listener line**, said once per dimension and only when a
  positional source of that dimension sounds without its listener (it
  used to be said for any scene with no listener, sources or not): a 2D
  game is not told it has no 3D ears. The latch clears when a listener
  of that dimension returns. A despawned listener leaves its sources
  unpositioned the next frame. "Sounds" means a voice the scene started
  and still holds: `Audio` does not report when a voice ends, so a
  `play_on_spawn` one-shot that has finished stays held (it is not
  started again) and still counts — its listener leaving again later
  says the line again, though nothing is audible. Telling finished voices
  apart would need the mixer to hand back their ids; not worth it for a
  log line.
- **Editor.** The 3D view's range sphere round a selected source was
  stage 147's (three great circles, nothing for range 0). This stage adds
  the listener: an ear icon (`👂`, in both of egui's default emoji
  faces) on a 3D entity with an `AudioListener` and no light, camera or
  source — a listener on the camera keeps the camera's icon — and, when
  selected, its ears' bar and an arrow down its −Z, the side its sounds
  are heard from. The view places a source and a listener as the runtime
  hears them (`heard_in`, then `world_matrix_3d`), not by their own
  `Transform3D`: ears on a transformless child of the camera get their
  icon and arrow at the camera, a source there its sphere. A light or a
  camera still needs its own transform to be marked.
- **Testing through a real mixer.** `Audio::feeding(sender)` is an
  `Audio` with no device whose commands go to a channel; a test drains
  it into a `Mixer` and renders. Core's
  `a_3d_scene_s_source_is_mixed_at_its_gains` plays a WAV of constant
  0.5 from a 3D source 5 m out and 30° right of a turned listener and
  reads both channels within 1 % of `0.5 · 0.25 · (cos, sin)(3π/8)`,
  then turns the listener round and reads them swapped.

## What the engines do

- **Godot** `AudioStreamPlayer3D`: attenuation models (inverse, inverse
  square, logarithmic) with a `max_distance` cut-off, an optional
  distance low-pass, Doppler, and a speaker pan scaled by a project-wide
  `panning_strength` (0.5 by default). No HRTF. Its split into 2D and 3D
  players, each heard by its own dimension's listener, is our shape; its
  inverse law with a cut-off is the step d046 rejected.
- **Unity** `AudioSource`: one `AudioListener` for both; `spatialBlend`
  fades a source from 2D (unpanned) to 3D, with rolloff curves, `spread`
  and Doppler, and HRTF through spatializer plugins. A blend knob answers
  "this sound is not positional", which our `range: 0.0` already says;
  one listener for both dimensions would mean measuring a 2D sprite in
  metres from a 3D camera.
- **Bevy**: a `SpatialListener` with two ear positions a gap apart, the
  source's gain to each ear from its distance to that ear (rodio's
  spatial sink). 2D uses the same listener with z = 0 — the "2D is 3D
  with z = 0" our CLAUDE.md forbids — and a two-ear distance pan is
  nearly centred for anything further than a few gaps away, where a
  direction pan is not.

**Why equal power and no HRTF yet.** An equal-power pan from the
direction is what all three ship by default, costs two multiplies per
voice the mixer already makes, and is the same law as 2D, so one mixer
serves both. HRTF needs a filter per voice and per ear (a convolution or
a tuned IIR pair) on the audio thread, which d046 kept free of
per-voice filtering; it is a feature of its own, and headphones-only.

## Not yet

- HRTF (front/back and elevation cues), a distance low-pass, Doppler,
  occlusion by geometry, reverb zones.
- A panning strength below hard (Godot's `panning_strength`): due right
  is hard right.
- A per-source attenuation curve choice: every source falls off by d046's
  squared-linear curve.
- A source's spread or size (a waterfall heard from its whole width), a
  directional cone (Unity's and Godot's emission angle).
- More than two speakers: the mixer is stereo.
- Dropping a sound file into the 3D view: it places in the 2D view; in
  3D, give a `Transform3D` entity an `AudioSource` through Add Component.
- The drawn pose: sources and listeners are heard at the ticked pose,
  up to a tick from where an interpolated body is drawn.
- No benchmark suite: mixing a 3D source is a matrix lookup and a
  quaternion turn per source per frame, beside 2D's.
