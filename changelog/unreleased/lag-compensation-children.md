### Fixed

- `fanalor-physics3d`, `fanalor-core`: lag compensation in 3D no longer
  costs what stands in the world around what is marked `LagCompensated`.
  Each fixed step's record, each `Net::rewound_3d` and what it hides of a
  peer read every `Parent` of the world to find the pieces under a few
  characters; they read only the links written since the last time (#290).

### Added

- `fanalor-scene`: `hierarchy::KeptChildren`, every parent's children kept
  from one look to the next, for what walks the hierarchy each step.
