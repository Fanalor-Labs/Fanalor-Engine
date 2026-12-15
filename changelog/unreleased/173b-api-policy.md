### Added
- **From 0.6.0 a patch keeps the API** (stage 173b,
  docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md): the public
  error enums and error structs and the settings, params, config and
  options structs are `#[non_exhaustive]`, so a 0.6.x patch may add a
  variant or a field without breaking a game. CI checks it once the
  workspace is at 0.6.0: every pull request to `main` runs `cargo
  semver-checks --release-type patch` against its own base, and a
  patch's release PR also against the newest tag of its minor.
- **Constructors and `with_…` setters for what a game builds**:
  `WindowConfig::new(title)` with `with_size(width, height)` and
  `with_title`; `PlayParams::new()` with `with_volume`, `with_pitch`,
  `with_pan`, `with_looping`, `with_bus`; `Advertise::new(name, game)`;
  and a setter per field on `NetConfig`, `ReplicationConfig`,
  `LagCompensation`, `Interest`, `ReplicationChannels`,
  `LobbyConfig`, `HostOptions`, `Advertise`, `SearchOptions`,
  `LobbyScreenConfig` and `NavSettings`.
- **`cargo xtask bench` builds with its own profile**, `bench`: release
  with one codegen unit and thin LTO, so a benchmark no longer moves
  with how the compiler happened to lay the code out. The first pull
  request across the change compares plain release (its base) with the
  profile (its head), and states a waiver for what the profile alone
  moved; later ones compare the profile with itself.

### Changed
- **Breaking, `fanalor-assets`, `fanalor-audio`, `fanalor-core`,
  `fanalor-gltf`, `fanalor-mcp`, `fanalor-nav`, `fanalor-net`,
  `fanalor-physics2d`, `fanalor-physics3d`, `fanalor-player`,
  `fanalor-render`, `fanalor-replication`, `fanalor-scene`,
  `fanalor-server`: their settings and error types can no longer be
  written as a literal or matched exhaustively outside their crate**
  (stage 173b). `WindowConfig { title, width, height }` becomes
  `WindowConfig::new(title).with_size(width, height)`; `PlayParams {
  volume: 0.5, ..PlayParams::default() }` becomes
  `PlayParams::new().with_volume(0.5)`; `NetConfig`, `ReplicationConfig`,
  `LagCompensation`, `Interest`, `ReplicationChannels`, `LobbyConfig`,
  `HostOptions`, `Advertise`, `SearchOptions`, `LobbyScreenConfig` and
  `NavSettings` likewise, through their setters
  (`LagCompensation::default().with_max_rewind(…)`). A type with no
  setters (`Settings`, `RenderSettings`, both `SolverParams`,
  `SleepParams`, `ServerOptions`, gltf's `Limits`, `PackOptions`, …) is
  built from `Default` and changed field by field:
  `let mut s = Settings::default(); s.vsync = false;`. A `match` on an
  engine error (`AssetError`, `SceneError`, `SessionError`,
  `SkinRefused`, `Mismatch`, `Unusable`, …) adds a `_` arm. What the
  engine hands a game to read — physics2d's `Overlaps`, stage 175's
  `ClipEventFired` and `FiredEvents` — is not built outside it: a test
  that wrote one as a literal starts from `Default` (`Overlaps`,
  `FiredEvents`) or keeps the one it was handed. The decision
  (docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md) lists all 80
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
