### Fixed
- **A predicted entity is no longer drawn in the past between two fixed
  steps.** What a snapshot said of its components that are not
  interpolated was written in the world as it came, as they were a round
  trip ago, and a frame with no fixed step in it (a screen over 60 Hz, or
  clocks a little apart) drew that: a blow back at its beginning, a sound
  heard twice. They now wait for the next step, which replays the
  inputs since; while a game does not predict, they are written as they
  come, as before. A loop of one's own tells the client each step's end
  with `ReplicationClient::end_step` (decision d139).
