### Fixed

- **A sound too far to be heard no longer keeps a voice, and no longer
  takes the music's.** A `play_on_spawn` `AudioSource` beyond its `range`
  gives its mixer voice back and keeps time without one; coming back into
  range it plays on from where it would be — a loop where the loop has
  got to, a one-shot that ended meanwhile not at all. A tenth of the range
  past the edge is a band where it keeps what it has, so a listener at the
  edge does not flicker it. In 2D and 3D alike; a source of `range: 0.0`
  and one with no listener of its dimension keep their voice as before.
  When the mixer is full it now takes a voice already fading out, then a
  sound placed in the world before one heard everywhere, then the one
  heard least, and the oldest only between equals — the music last of
  all. A scene with music and 64 loops a kilometre away used to silence
  the music (#258).

### Added

- **`PlayParams::priority`** (`with_priority`; `DEFAULT_PRIORITY`,
  `PLACED_PRIORITY`, `MUSIC_PRIORITY`): which voices a full mixer keeps,
  higher kept longer. Left at the default, the engine plays positional
  sources and `play_at` lower and the music highest (#258).
- **`PlayParams::offset`** (`with_offset`): where in the clip a voice
  begins, streamed clips included; a looping one wraps into its loop
  (#258).
