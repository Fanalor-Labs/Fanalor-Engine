# 173b — From 0.6, a patch keeps the API

Stage 173b of 0.6 (its spec's "Decided with the user" items 1 and 3;
the spec was deleted at the release, as each one is). 0.6.0 is a minor
before 1.0 and may break; from it on, a 0.6.x patch may not. This stage
makes the rule mechanical, finishes the naming review the rule would
otherwise freeze, and gives the benchmarks the build profile d150
measured.

## Why now

0.5.2 broke `RenderSettings`, physics2d's `SolverParams` and `Overlaps`
by a field each — every struct literal of them stopped compiling — and
0.5.3 stayed additive only by choice: d158 marked the one new error
`#[non_exhaustive]`, d159 put the HUD scale in a second file because
`Settings` could not grow. A patch that fixes a bug often needs one more
field or one more error; without the mark that is a break.

What the others do: Bevy breaks in every minor and keeps nothing between
them; winit 0.30 (vendored source read) builds its `WindowAttributes`
from `Default` and `with_…` setters — a `pub(crate)` field keeps it from
being written as a literal, so it can grow in a patch — and marks enums
it expects to grow (`KeyCode`, `ImePurpose`) `#[non_exhaustive]`; Godot
keeps its patch releases compatible for scripts and GDExtension. We take
winit's shape with the attribute instead of a hidden field, because the
attribute says what it is for and leaves every field readable and
writable: a marked type gains fields and variants in a patch, and a user
who built it the supported way never notices.

## The rule

`#[non_exhaustive]` on every **public error enum and error struct** of
an engine library crate — an error found by what it is, an `impl Error`
or the `E` of a public `Result<_, E>`, not by a name ending in `Error`
— on every **settings, params, config, options or limits struct whose
fields are all public**, its sub-settings included, and on **the
records a step or a frame hands a game that a patch is likeliest to
grow**: physics2d's `Overlaps` (0.5.2 broke it by a field) and stage
175's fired clip events. Outside the crate a marked struct cannot be written as a literal (with
`..Default::default()` included) and a marked enum cannot be matched
without a `_` arm; inside its crate nothing changes.

### Marked: 80 types

| Crate | Error enums (46) | Structs (34) |
| --- | --- | --- |
| `fanalor-assets` | `AssetError`, `AtlasError`, `MeshPathError`, `pack::PackError`, `packer::PackError` | `ClipSettings`, `PackOptions` |
| `fanalor-audio` | `AudioError` | `BusSettings`, `PlayParams` |
| `fanalor-core` | `HeadlessError`, `LoadError`, `LobbyScreenError`, `MapError`, `OptionsError`, `SaveError`, `ScreenshotError`, `SettingsError`, `game::stamp::Mismatch` | `LobbyScreenConfig`, `OptionsConfig`, `RenderSettings`, `Settings`, `WindowConfig`, `game::built::NoBuiltLibrary` (an error struct) |
| `fanalor-gltf` | `GltfError` | `Limits` |
| `fanalor-mcp` | `PathError` | `ToolError` (an error struct) |
| `fanalor-nav` | | `NavSettings` |
| `fanalor-net` | `DiscoveryError`, `LobbyError`, `SendError`, `SessionError`, `TransportError` | `Advertise`, `DiscoveryLimits`, `HostOptions`, `LobbyConfig`, `NetConfig`, `SearchOptions`, `WebSocketLimits` |
| `fanalor-physics2d` | | `SolverParams`, `Overlaps` (a step's output) |
| `fanalor-physics3d` | `ShapeError`, `usable::Unusable` | `SolverParams` |
| `fanalor-player` | `ManifestError` | |
| `fanalor-render` | `GpuInitError` (d158, already), `GraphError`, `MeshDataError`, `PanoramaError`, `PollError`, `ReadbackError`, `TextureError`, `render3d::InstanceRefused`, `render3d::SkinRefused` | |
| `fanalor-replication` | | `ReplicationConfig`, `LagCompensation`, `Interest`, `ReplicationChannels` |
| `fanalor-scene` | `HierarchyError`, `PolygonError`, `ReplicateError`, `RonAssetError`, `SceneError`, `TableError`, `ThemeError`, `WorldRegionsError`, `WriteError`, `hierarchy::dimension::Problem` | `EditError` (an error struct), `SleepParams`, `transform3d::wire::NotSmallestThree` (an error struct); `ClipEventFired`, `FiredEvents`, `ClipSoundDue` (stage 175) |
| `fanalor-server` | `ArgError`, `ServerError` | `ServerOptions` |

Eleven of these were found by the stage's review, after the first 66:
the name grep this stage started from (the spec's) sees only names
ending in `Error`, `Settings`, `Params`, `Options`, `Config` or
`Limits`, so `Mismatch`, `NoBuiltLibrary`, `Unusable`, `Problem`,
`NotSmallestThree`, `SkinRefused` and `InstanceRefused` (every one an
`impl Error` or a public `Result`'s `E`), `ReplicationConfig`'s three
sub-settings and `Overlaps` slipped past it. A sweep by `impl Error` and
by `Result<_, E>` now finds no unmarked public error but the three
below. `LagCompensation`, `Interest` and `ReplicationChannels` gained a
setter per field (`fanalor-replication/src/setters.rs`), and the two
`LagCompensation { max_rewind, .. }` literals in core's lag
compensation tests moved to `with_max_rewind`.

Stage 175's fired clip events, merged into this branch after 175 landed,
are marked too: `ClipEventFired` (an event as a game reads it),
`FiredEvents` (a frame's list of them) and the doc-hidden `ClipSoundDue`
(its sounds, scene-to-core plumbing). The engine builds them and a game
only reads them, so the mark costs nothing today, and the likeliest patch
to an event — one more thing a game learns about it, such as its time —
is a field. Older records a frame hands a game (`CollisionEvent2D`,
`JointBroken2D`, …) stay exhaustive: each is a handful of fixed facts
about one event, none has grown since it landed, and marking them all is
a break of its own, left for review (Not yet). 175's `ClipEvent` and `ClipSound` are authored
data, written in a `.gltf.import.ron` or a clip file and built in a game
as `ClipEvent::new(…)` or a literal — they grow in a minor, as a
component does. Stage 174 added no error or settings type: its new
errors are variants of `GltfError` and `AssetError`, both marked. Stages
176 and 181, running beside
this one, follow it for any settings, params or error type they add.

### Left exhaustive, and why

- **Components** (`Transform2D`, `Camera3D`, `Bloom`, `Shadows3D`, …):
  they grow in minors, and a scene literal is how a game builds them; a
  patch that needs a component field waits for the minor.
- **A pass's input that mirrors a component**: render's `PostSettings`,
  `BloomSettings`, `ShadowSettings3D` and `AutoSettings` are the
  `PostProcess`, `Bloom`, `Shadows3D` and `Exposure3D::Auto` components
  as numbers, built field for field by `fanalor-scene` and by render's
  tests. A field in one is a field in its component, so it lands in a
  minor anyway; marking them would only turn those conversions into
  field-by-field assignments for nothing.
- **A struct with a private field already**: `Tick` is never built by a
  game, and its `scenes`, `prefabs` and `registry` fields are private, so
  a literal of it never compiled outside `fanalor-core` and a field added
  in a patch breaks nothing. Marking it would pin nothing (its
  `compile_fail` doctest failed with the mark removed — the check below
  caught it). `CodecError(postcard::Error)` is the same: its field is
  private.
- **Binary-private types**: `fanalor-player`'s `ArgError` and
  `LaunchError` live in its `main.rs` modules, not its library.
- **What a `Result` carries that is not an error**: scene's
  `SceneFile` (what `format::migrate::upgrade` answers) and render's
  `Uniform` (a material's authored value) came up in the `Result<_, E>`
  sweep as the `T`; they are data.
- **Crates that are not API**: `fanalor-editor` (a binary), `xtask`,
  `fanalor-bench` (its `Config`, `ReportError`) and `fanalor-testkit`
  (`publish = false`); the sample games.

### How a game builds a marked struct

From `Default` (or a constructor), then field by field — the fields stay
public — or, for the structs games build, through constructors that take
what has no sensible default and a `with_…` setter per public field:

| Type | Built as |
| --- | --- |
| `WindowConfig` | `WindowConfig::new(title)`, `.with_size(w, h)`, `.with_title(…)` |
| `PlayParams` | `PlayParams::new()` (the defaults) `.with_volume(0.5)` … `.with_bus(…)` |
| `NetConfig` | `NetConfig::default().with_protocol(PROTOCOL)` and a setter per field |
| `ReplicationConfig` | `ReplicationConfig::default().with_interest(Some(Interest::new(14.0)))` … |
| `LobbyConfig` | `LobbyConfig::default().with_min_players(2).with_late_join(LateJoin::Play)` … |
| `HostOptions` | `HostOptions::default().with_listen(true).with_discovery(…)` … |
| `Advertise` | `Advertise::new(name, game)` and a setter per field |
| `SearchOptions` | `SearchOptions::for_game(game, &config)` (kept) and a setter per field |
| `LobbyScreenConfig` | `LobbyScreenConfig::for_game(game)` (kept) `.with_host(…).with_lobby(…)` … |
| `NavSettings` | `NavSettings::default().with_clearance(…)` … |
| `LagCompensation` | `LagCompensation::default().with_max_rewind(…)` and a setter per field |
| `Interest` | `Interest::new(radius)` (kept) and a setter per field |
| `ReplicationChannels` | `ReplicationChannels::default().with_input(…)` and a setter per field |

Every literal the spec listed moved to them: `App::new(WindowConfig { … })`
in the five games' `main.rs`, arena's and courtyard's `src/bin/server.rs`,
`fanalor-server`'s and the editor's binaries and the player;
`crates/xtask/template/main.rs.tpl` and `lobby.rs.tpl`; the courtyard's
and arena's `session.rs` and `lobby.rs`; every `PlayParams { … }`; guide
chapter 8's snippets (its `<!-- ci -->` blocks are commands, unchanged)
and chapter 4's `NavSettings`. So did ~100 literals in the crates' own
integration tests and in other engine crates (`Limits` in gltf's tests,
the net and core lobby tests): a test outside the crate is a game as far
as the compiler is concerned. No `match` outside a crate named every
variant of a marked error, so no `_` arm had to be added.

## The check

- **A `compile_fail` doctest per marked type: 80.** A struct's builds
  it as a literal from its own fields (`fn rebuilt(s: S) -> S { S { a:
  s.a, … } }` — no `Default` needed); an enum's matches every variant
  with no `_` arm. `compile_fail` passes on *any* error, and error codes
  are checked only on nightly, so a typo would pin nothing: the first 66 were
  run twice — with the marks, all 66 refuse to compile; with every
  `#[non_exhaustive]` stripped from the crates, 66 of 66 compiled (one
  more, `Tick`'s, did not, which is how its private fields were found and
  its mark dropped); after 175 merged, its three were checked the same
  way, 3 of 3 compiling with the mark taken off, and so were the
  review's eleven, 11 of 11. CONVENTIONS.md ("Public types a patch may grow")
  makes that the rule for the next one.
- **`crates/fanalor-core/tests/non_exhaustive.rs`** builds `Settings`,
  `RenderSettings`, `WindowConfig` (800 × 600 through `with_size`; 1280 ×
  720 unsized) and both `SolverParams` from outside their crates, the
  ways a game can, and checks the fields left alone kept their defaults.
- **CI's `semver` job** (`.github/scripts/semver.sh`) runs `cargo
  semver-checks --workspace --release-type patch` on pull requests to
  `main`, in two halves:
  1. **every pull request against its own base**
     (`github.event.pull_request.base.sha`): it answers for exactly its
     change. A first design compared every pull request with the newest
     `v0.6.*` tag; once a minor's break landed on `main` on purpose,
     every later pull request would have been red for it. Against the
     base, the break is red on its own pull request only;
  2. **a patch's release PR also against the newest tag of its minor**
     (a `release/*` branch, or a workspace version other than that
     tag's): everything merged since the release, at once. Pre-release
     tags (with a `-`) are left out and tags sort by version; with no
     tag of the minor yet (0.6.0 before it is tagged, or a minor's own
     release branch) it says so and skips this half.

  Nothing is compared while the workspace's version is below 0.6.0 (the
  0.6 work itself is a minor); the job says so. Left out, each by name:
  the sample games (any manifest under `games/`) and every package the
  baseline does not have — cargo-semver-checks 0.52.0 stops with
  "package `X` not found" on one (`src/rustdoc_gen.rs`), and a new crate
  has no API to keep yet. A baseline with no published package of HEAD's
  is skipped, said so. `--release-type patch` always: before 1.0, with
  the version unchanged, the tool assumes a minor and lets a break
  through — the first trial below passed a removed method until it was
  given. The script was run dry here against `c10ffcc` (the five games
  excluded), against a base from before the engine's crate names (every
  package excluded and the half skipped), and in a throwaway clone with
  `v0.6.0` and `v0.6.1-rc.1` tagged (a 0.6.1 branch compared with
  `v0.6.0`, the rc ignored; a 0.6.0 feature branch not; `release/0.7.0`
  told there is no `v0.7.*` tag). **The toolchain is pinned with the
  tool**: Rust 1.100.0 and cargo-semver-checks 0.52.0, the pair the
  trials below ran. The tool reads rustdoc's JSON, whose format moves
  with the compiler, so a floating `stable` could break the job on a
  Rust release with no change of ours. Bump both in one pull request,
  when a new pair has passed trials 1–3 below again, or when the job
  fails on a rustdoc format the pinned tool does not read. A pull
  request that breaks the API on purpose expects the job red and says
  so (docs/RELEASE.md, "In CI").
- **The scratch branch** (`scratch/173b-semver`, local, off this stage's
  commit `bc8e276` as the baseline; `cargo-semver-checks` 0.52.0):
  1. a `pub resizable: bool` added to the marked `WindowConfig`:
     **passed**, 235 checks, 0 failed;
  2. `WindowConfig::with_title` removed: **failed**,
     `inherent_method_missing`, exit 100;
  3. the control, a field added to the exhaustive `BloomSettings`:
     **failed**, `constructible_struct_adds_field` — what the mark
     protects against;
  4. the command the job runs over the workspace (`--workspace`, the
     five games excluded, `RUSTFLAGS` empty), this branch against
     `bc8e276`: **passed**, 18 library crates checked, each "no semver
     update required", in 4 min 21 s on the container; `xtask`,
     `fanalor-bench` and `fanalor-testkit` (`publish = false`) and the
     editor (a binary, no library) not checked.

## The suffix review

CLAUDE.md's naming rule, applied to every public type rather than only
components: each public `…3D` type listed, its bare name looked for.
The rule as applied: **a 2D type is suffixed when its twin exists — the
same role, public, in any engine library crate** (`ContactPoint2D`
beside physics3d's `ContactPoint3D`, `Lighting2D` beside render's
`Lighting3D`). A pass's own word with no twin of the same role stays,
even where a type of another role shares the name (render's 2D
`PointLight`: the scene's `PointLight3D` is a component, whose 2D twin
is `PointLight2D`); so do 3D types with no 2D counterpart, what both
dimensions share, and names whose only twin is not public API (the
editor's). None is a key a `.ron` file stores (an
enum's type name never is; the shipped files grepped), so no migration
row.

| Bare name | Twin | Verdict |
| --- | --- | --- |
| scene `JointKind`, `JointImpulses` | `JointKind3D`, `JointImpulses3D` | **renamed** `JointKind2D`, `JointImpulses2D` |
| physics2d `ContactPoint`, `Touching` | `ContactPoint3D`, `Touching3D` | **renamed** `ContactPoint2D`, `Touching2D` |
| physics2d `query` (and core's re-export) | physics3d `query3d` | **renamed** `query2d` (`query/` → `query2d/`) |
| scene `Shot` | `Shot3D` ("the twin of `Shot`", its own doc said) | **renamed** `Shot2D` |
| render `Lighting` | render `Lighting3D` | **renamed** `Lighting2D`: same crate, same role (a frame's lights) |
| render `SkinVertex` | render `SkinVertex3D` | **renamed** `SkinVertex2D`, as `Vertex2D`/`Vertex3D` |
| render `MeshDraw` | render `MeshDraw3D` | **renamed** `MeshDraw2D`: one draw a pass records, in each pass |
| render `PointLight` (2D pass) | scene `PointLight3D`; render3d has `PunctualLight` | **stays**: the 2D pass's word; the scene's twins are `PointLight2D`/`PointLight3D` already, and render3d's counterpart has another name |
| `render3d::DirectionalLight` | scene `DirectionalLight3D` | **stays**: a 3D type in `render3d`, the 3D pass's word; no 2D pass has one. The spec listed it among render's *2D* types; it is not |
| `render3d::Fog` | scene `Fog3D` | **stays**, as `DirectionalLight` |
| scene `Viewport` | editor `Viewport3D` | **stays**: `Camera2D` and `Camera3D` both carry it — shared; `Viewport3D` is the editor's 3D view state, another concept |
| gltf `Camera`, `Mesh`, `Skin`, `Projection`; assets `Grid`, `Handle`; editor `View`, `Drag`, `Handle`, … | `…3D` elsewhere | **stay**: another concept (glTF's own data, an atlas grid, an asset handle) or not API (the editor is a binary) |

`IkProblem` goes with `TwoBoneIk` in stage 176, as the spec says. Every
caller in the tree, the guide (chapter 8), README's query
snippet and ARCHITECTURE.md's crate table moved; `rg` finds no `pub`
item under a bare renamed name. 3d-overview "Naming" item 10 and its
0.6 table hold the result.

## The bench profile

`[profile.bench]` in the root manifest: release with `codegen-units = 1`
and `lto = "thin"`, the candidate d150 measured ("The release profile,
measured": `encode-diff-postcard` moved 29 % by layout under the
defaults, −3 % under this). `cargo xtask bench` builds `--profile bench`
and CI's bench job builds both sides with it; cargo puts a `bench` build
in `target/release` — the folder `--release` uses too, so switching
between the two rebuilds what they share — and the job's paths stay.
**The first pull request across this change compares profiles, not
code**: CI builds its base with `--profile bench` as well, but a base
without `[profile.bench]` gets cargo's built-in one, plain release, so
that one comparison is plain release (base) against thin LTO (head). A
benchmark it moves past its threshold is the profile's doing (d150
measured `batch/sprites` 21–34 % slower under it, most others faster):
that pull request names each and states the waiver in its body, and
every later comparison is the profile against itself. `--release` everyday
builds and `dist` (d154) are unchanged. This reverses d150's "the bench
builds keep the defaults", as the user decided for 0.6 (the spec's
"Decided with the user"): the noise stays, and so do the thresholds, but
a layout effect no longer passes for a regression. The cost is d150's: a
clean bench build here took 13 min 55 s (four cores, under load), a
rebuild after the split 3 min 24 s. One codegen unit did not end layout
effects: it makes any change shift every function after it, and an
unchanged loop landing elsewhere in its cache line still failed CI's
check; bench builds also align every function to 64 bytes since d160.

**d157's `continuous.rs` split lands with it**, move-only, its own
commit: `fanalor-physics2d/src/continuous.rs` (402 lines) keeps the two
passes; `continuous/mover.rs` (which bodies are fast), `target.rs`
(what they are swept against) and `impact.rs` (the first meet and the
stop) take the rest, items made `pub(super)` and nothing else changed
(a line-multiset diff of old against new differs only in rustfmt's
wrapping of one signature and blank lines).

Measured across the split, both binaries with the bench profile, three
interleaved rounds each, best run compared (on a 4-core container at a
load of ~10 from parallel builds — noisy, as the spreads show):

| Benchmark | Before | After | Change | Threshold | Spread before / after |
| --- | --- | --- | --- | --- | --- |
| `replication3d/encode-diff-postcard/1k-transforms` | 75.5 µs | 73.1 µs | −3.2 % | 40 % | 4.2 % / 15.5 % |
| `lag/record/100-entities` | 1.169 µs | 1.167 µs | −0.1 % | 15 % | 19.8 % / 0.9 % |

Both within their thresholds: the layout effect d157 saw on CI's CPU
(`lag/record` 15 % slower twice) does not appear with one codegen unit
and thin LTO here. CI's own runners are the judge on the pull request.

## Where the spec was wrong or short

- **The grep's counts, reconciled.** Its 44 error enums are the 41
  marked plus `fanalor-player`'s `ArgError` and `LaunchError` (private to
  the binary) and `fanalor-bench`'s `ReportError` (not API). Its 3 error
  structs are `ToolError` and `EditError`, marked, and `CodecError`,
  whose field is private. Its 28 settings-like structs counted
  `UiSettings`, gone in 173a; of the 27 left, 22 are marked, and
  `PostSettings`, `BloomSettings`, `AutoSettings` (render pass inputs,
  above), the bench's `Config` and the editor's `EditorSettings` (not
  API) stay. `Advertise` matched no suffix the grep looked for and is
  marked anyway — a game builds it — making 23. `ShadowSettings3D`, the
  fourth pass input, also escaped the grep (its name ends in `3D`).
- **render's `DirectionalLight` is not a 2D type**: it is
  `render3d::DirectionalLight`, the 3D pass's sun. The 2D pass's lights
  are `PointLight` alone.
- **Two more suffix leftovers** the spec's list missed: render's
  `SkinVertex` and `MeshDraw`, both with a `…3D` twin in the same crate.
- **`Tick` is not a struct literal anywhere** — its private fields
  already forbid one — so the mark would have been redundant.
- **`cargo semver-checks` alone does not enforce a patch**: before 1.0,
  with the version unchanged, it assumes a minor and lets a removed
  method through; the job needs `--release-type patch`.
- **No `_` arm was missing**: no code outside a crate matched every
  variant of one of its errors, so marking them broke only literals.

## Not yet

- **`cargo semver-checks` runs only from 0.6.0's tag**: until then the
  job passes with a notice. The first real run is the first pull request
  after the release.
- **Older event records** (`CollisionEvent2D`/`3D`, `JointBroken2D`/`3D`,
  …) stay exhaustive; whether every record a frame hands a game joins
  the rule, as 175's and `Overlaps` did, is for review.
- **A patch after a minor's break has landed on `main`** cannot come
  from `main`: its release PR would be red against the tag. Stage 187
  cuts it from a branch off the tag, `support/0.6`
  ([decision 187](187-the-last-minor-is-patched-on-its-own-branch.md)),
  runs this job on pull requests to it, and takes the newest tag from
  HEAD's own history, as `main` is no patch of a tag it does not hold.
- **Setters for structs games do not build** (`Limits`, `SolverParams`,
  `Settings`, `RenderSettings`, `PackOptions`, `ServerOptions`, …): built
  from `Default` and changed field by field, as the test does. A setter
  lands when a game, a template or the guide builds one in an expression.
- **Error codes in the pins**: `compile_fail,E0639` / `E0004` would make
  each doctest fail only for the right reason, but rustdoc checks codes on
  nightly only; the strip-the-marks run above stands in, by hand. A
  `cargo xtask conventions` check that every marked type has its doctest
  would make the count mechanical.
- **Components a patch may need to grow** stay exhaustive by design; a
  patch that cannot wait for the minor would need a new component beside
  the old, not a field.
- **The 2D `PointLight` of `fanalor-render`** may be renamed if the 3D
  pass ever gains a `PointLight3D` of its own (it has `PunctualLight`).
