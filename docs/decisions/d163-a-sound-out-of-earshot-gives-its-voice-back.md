# A sound out of earshot gives its voice back, and a full mixer takes the one missed least

Issue #258, from a game with fires, forges and water in every zone: a
`play_on_spawn` source kept its voice for as long as it lived, at volume
zero beyond its `range`, and the mixer (64 voices, d046) took the oldest
when full. Sixty loops in a scene took the first voices begun, the music
among them, and the far ones were silent anyway. Two fixes, either of
which ends that example; both, because each covers what the other cannot.

## Virtual voices: a source out of earshot holds no voice

`fanalor-core` `app/audio.rs`, `reach.rs`, `timeline.rs`.

- **Out of earshot is past the range, with a band.** A positional scene
  source holding a voice lets it go past `LET_GO` (1.1) times its range,
  and one without a voice takes one only inside the range. Between the two
  it keeps what it has, so a listener standing at the edge does not take
  and give back a voice every frame. Nothing is heard in the band: d046's
  falloff is exactly zero at the range, so the voice let go is already
  silent (no click) and the one taken starts from silence. A multiple of
  the range rather than a distance, so the band is the same for pixels
  and metres. Both dimensions: the distance is the 2D listener's in the
  plane, the 3D listener's in metres, each source by its own dimension's
  ears (158).
- **Never virtual:** a source of range zero (the music, a UI sound —
  heard everywhere), and any positional source with no listener of its
  dimension, which plays flat (d046, 158). A distance that is not a number
  keeps what it had; that place is already heard silent and said.
- **It keeps time without a voice.** `Audio` does not report a voice's
  place and asking the audio thread would be a round trip per source, so
  the scene works it out: a `Timeline` per source, the scene clock (the
  frames' deltas) since the voice began, at its pitch, from where it
  began. Coming back, the voice is begun there — `PlayParams::offset` —
  so a forge heard again is mid-hammer where it would be, not at its first
  blow. The mixer's clock and the frames' drift apart by the device's
  error, a few samples a minute; an ambience coming back into earshot does
  not hear it.
- **A loop wraps; a one-shot ends.** A looping voice begun past its loop's
  end begins where the loop would have got to (`Clip::frame_at`, the same
  arithmetic a playing voice wraps by, loop points included). A one-shot
  that would have ended while out of earshot has ended: it never takes a
  voice again, and it stays started — `play_on_spawn` means once. The
  engine has no "finished" signal for a scene source (158: `Audio` does
  not say when a voice ends); this adds none, and a one-shot that played
  out out of earshot now is not counted by the missing-listener line, one
  that played out on its voice still is.
- **Streamed clips seek.** A streamed clip's decoder already sought back
  to its loop's start (symphonia 0.6's `FormatReader::seek` with
  `SeekMode::Accurate`, a preroll, frames before the target dropped by
  timestamp). Beginning at an offset is the same seek before priming, on
  the main thread where the decoder is opened and primed anyway: WAV
  computes the byte, Vorbis bisects its pages. A container that cannot
  seek is decoded from its start to the offset — exact, slower, and not a
  format this engine ships. A one-shot asked to begin past its end ends
  without decoding a packet.
- **What it costs.** A source holding no voice costs its place and a
  distance a frame — no `SetGain` message to the mixer, which every far
  source used to send every frame — and one that played out costs
  nothing. Checking virtual sources less often was not done: the place is
  the cost, and a source that came into earshot a few frames late would
  be heard late.
- **What stays on its voice:** a one-shot placed by `TickAudio::play_at`.
  The game holds its `VoiceId` and may stop or fade it; a voice taken
  again would be a new id the game does not know. It lasts its clip's
  length at most, and it is the first a full mixer takes (below).

## Stealing: the voice missed least

`fanalor-audio` `mixer/steal.rs`. When a voice needs room, the mixer takes,
in this order:

1. **one already fading to its end** — told to stop; it was going;
2. **the lowest `PlayParams::priority`** — a new field, higher kept
   longer, `DEFAULT_PRIORITY` (128) unless said;
3. **the one heard least** — its two gains squared (its volume squared,
   wherever panned), times its fader, times its bus's volume, all as
   they are heading rather than where the ramps are, so a voice just
   moved out of earshot already counts as silent;
4. **the oldest** of equals — d046's rule, now a tie-break.

The engine fills in priority when the caller left the default: a sound
placed in the world (a positional `AudioSource`, a positional `play_at`)
plays at `PLACED_PRIORITY` (64), the music (`Audio::play_music`) at
`MUSIC_PRIORITY` (255). So a sound heard everywhere (a UI click, a flat
one-shot) is never taken while a placed one is there to take, and the
music is the last of all. A priority the game set is kept, the music's
included.

`AudioSource` gains no priority field. Its struct is not
`#[non_exhaustive]` and its fields are public, so a field is a breaking
change in a patch (173b); and its range already says what the ladder
needs — positional or heard everywhere. A game wanting one ambience kept
over another plays it itself with `with_priority`, or waits for the
field in 0.7.

## What the engines do

- **Unity**: every `AudioSource` has a `priority` (0 most important, 256
  least, 128 default) and FMOD underneath makes the quietest and least
  important voices virtual past the real-voice count (32 by default),
  resuming them where they would be. Its two knobs are ours: priority
  first, audibility second. Its numbers run the other way (0 is kept);
  ours run as Rust reads `Ord`, higher kept.
- **FMOD / Wwise**: virtual voices are the designed answer — a voice below
  an audibility threshold, or past its max distance, stops mixing and
  keeps a virtual cursor; Wwise's "play from elapsed time" on return is
  `PlayParams::offset`. Both also cap voices per sound, which this does
  not need yet.
- **Godot**: `AudioStreamPlayer3D.max_distance` silences past it, and
  `max_polyphony` caps a player's own voices; there is no engine-wide
  steal and no virtualisation — a far player still mixes, at zero. That
  is the shape #258 reported.
- **Unreal**: sound concurrency groups with a resolution rule (stop
  oldest, stop quietest, stop lowest priority) and "virtualize when
  silent" on looping sounds, which restarts them at the right time — the
  same pair as here.

**Why the scene does it and not the mixer.** The mixer has no place for a
source and no listener; the scene has both. Releasing and taking voices
is main-thread work on main-thread facts, and the mixer stays pure
arithmetic over voices it was given (d046). The mixer does the stealing
because only it knows what is playing when the room runs out.

## Patch safety (173b)

`PlayParams` is `#[non_exhaustive]`: `priority` and `offset` are new
fields with defaults that play as before, plus `with_priority`,
`with_offset` and three associated consts. `Voice` gains three methods.
`stream::start`'s signature is unchanged; the offset path is
crate-private. `Command`, `AudioSource` and every scene file are
untouched.

## Not yet

- A `priority` on `AudioSource` (above), and a limit on voices per clip.
- Re-taking a voice the mixer stole from a scene source that is still in
  earshot: the scene does not know it was stolen until the source leaves
  and comes back.
- Virtualising `play_at` one-shots (above).
- Checking far sources' places less often than every frame.
