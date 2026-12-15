### Added
- **From 0.6.0 a patch keeps the API** (stage 173b,
  docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md): the public
  error enums and error structs and the settings, params, config and
  options structs are `#[non_exhaustive]`, so a 0.6.x patch may add a
  variant or a field without breaking a game. CI checks it: a pull
  request to `main` runs `cargo semver-checks --release-type patch`
  against the newest `v0.6.*` tag (a notice until 0.6.0 is tagged).
- **Constructors and `with_…` setters for what a game builds**:
  `WindowConfig::new(title)` with `with_size(width, height)` and
  `with_title`; `PlayParams::new()` with `with_volume`, `with_pitch`,
  `with_pan`, `with_looping`, `with_bus`; `Advertise::new(name, game)`;
  and a setter per field on `NetConfig`, `ReplicationConfig`,
  `LobbyConfig`, `HostOptions`, `Advertise`, `SearchOptions`,
  `LobbyScreenConfig` and `NavSettings`.
- **`cargo xtask bench` builds with its own profile**, `bench`: release
  with one codegen unit and thin LTO, so a benchmark no longer moves
  with how the compiler happened to lay the code out. CI's comparison
  is re-recorded once, on the first pull request across the change.

### Changed
- **Breaking, every engine library: a settings or error type can no
  longer be written as a literal or matched exhaustively outside its
  crate** (stage 173b). `WindowConfig { title, width, height }` becomes
  `WindowConfig::new(title).with_size(width, height)`; `PlayParams {
  volume: 0.5, ..PlayParams::default() }` becomes
  `PlayParams::new().with_volume(0.5)`; `NetConfig`, `ReplicationConfig`,
  `LobbyConfig`, `HostOptions`, `Advertise`, `SearchOptions`,
  `LobbyScreenConfig` and `NavSettings` likewise, through their
  setters. A type with no setters (`Settings`, `RenderSettings`, both
  `SolverParams`, `SleepParams`, `ServerOptions`, gltf's `Limits`,
  `PackOptions`, …) is built from `Default` and changed field by field:
  `let mut s = Settings::default(); s.vsync = false;`. A `match` on an
  engine error (`AssetError`, `SceneError`, `SessionError`, …) adds a
  `_` arm. Stage 175's `ClipEventFired` and `FiredEvents` are read, not
  built: a game that wrote one as a literal (in a test) builds it in the
  engine's way or keeps the one it was handed. The decision lists all 69
  types.
- **Breaking, `fanalor-scene`, `fanalor-physics2d`, `fanalor-render`,
  `fanalor-core`: the 2D names whose 3D twin exists carry `2D`** (stage
  173b). Rename `JointKind` → `JointKind2D`, `JointImpulses` →
  `JointImpulses2D`, `ContactPoint` → `ContactPoint2D`, `Touching` →
  `Touching2D`, `Shot` → `Shot2D`, and render's `Lighting`,
  `SkinVertex`, `MeshDraw` → `Lighting2D`, `SkinVertex2D`, `MeshDraw2D`;
  physics2d's `query` module (and `fanalor_core::query`) is `query2d`, so
  `query::ray` becomes `query2d::ray`. Scene, prefab and clip files are
  unaffected: none stores these names.
