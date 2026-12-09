# Shipped builds use a `dist` profile, and `--release` keeps the defaults

After 0.5.0. d150 ("The release profile, measured") put `lto = "fat"`
with `codegen-units = 1` against the default release profile: the
sandbox wasm 15.2 % smaller raw and 7.4 % gzipped, the native player
16.5 % smaller stripped, the benchmark suite about 7 % faster (geometric
mean of medians), a clean build about as long, and a relink after an edit
2–8 s → about 2.5 min. It did not steady the benchmarks' layout noise.

- **A `dist` profile in the root `Cargo.toml`**: `inherits = "release"`,
  `lto = "fat"`, `codegen-units = 1`, nothing else. `cargo xtask dist`
  builds every artifact it ships with `--profile dist` — the player or the
  game's binary, the game's dedicated server, and the wasm for `--web` —
  and reads them from `target/[<triple>/]dist/`. The name is spelled once,
  `crates/xtask/src/profile.rs`, which also runs the build and works out
  the folder. cargo-dist generates the same `[profile.dist]` (release
  plus LTO) for what it ships, and Bevy's guide puts a size profile for
  the web beside `release` rather than in it: what people ship from is
  not what they iterate with.
- **`--release` keeps the defaults.** The benchmarks (`cargo xtask
  bench`, the CI bench job) stay on it: under fat LTO one benchmark's
  layout effect goes but the suite's noise does not, so the threshold
  stays 40 % (d150) and nothing is gained for a relink of minutes on every
  base and head build. Everyday release runs keep their seconds-long
  relink.
- **Not set**: `panic = "abort"` would change what a panic does (the job
  pool, `fanalor-jobs`, catches a task's panic and hands it to whoever
  joins the task), `strip` would take the symbols from a crash's
  backtrace, and `opt-level = "s"` or `"z"` trades speed for a size the
  hosts already gzip. None was measured to be needed; each waits for a
  game that asks.
- **What it costs**: every shipped build links the whole engine as one
  unit, minutes per binary rather than seconds. A package with a `cdylib`
  (every game, so its server too) does not reuse dependencies built for
  one without (the player), so a target dir that builds both builds them
  twice. Measured when it landed (4 cores, one target dir, in this
  order): `dist --web` of dodge from clean 325 s (a `--release` wasm
  build of it 174 s; the dependencies take as long, the difference is
  the link); breakout after it 146 s, of which the wasm's link
  140 s (`--release`: 2.6 s); the courtyard after both 703 s — its wasm
  297 s, its server natively, dependencies and all, 402 s; dodge native
  after that 223 s, all link. dodge's wasm went from 22 177 288 to
  18 813 343 bytes (−15.2 %), 6 566 170 to 6 084 450 gzipped (`gzip -9`,
  −7.3 %); breakout's −15.2 % and −7.5 %.
- **CI pays it where it ships.** The Pages job (four web games and the
  courtyard's server, one target dir; `rust-cache` keeps third-party
  dependencies, not the engine's crates) adds about a link per binary:
  roughly 10–15 minutes. The web player job builds through `dist --web`
  as people ship (seven distinct wasm binaries — the player, the
  `mouse_look` example, the platformer, the arena, the courtyard and the
  guide's two games — and the arena's and the courtyard's servers): under
  `dist` it would add about 20–25 minutes to every pull request (an
  18-minute job today) and build the wasm dependencies twice (the player
  has no `cdylib`, the games do). So that job sets
  `FANALOR_DIST_PROFILE=release`, which `profile.rs` reads to build the
  same artifacts with plain `release`; only `dist` and `release` are
  accepted, anything else is an error. What its tests check — the page,
  the pack, the frame drawn — does not depend on how the binary was
  linked, and the Pages job, on every push to main, still builds all four
  hosted games and a server with `dist`. The bench job is untouched.

d106's "no size profile" is answered by this one: LTO no longer changes
the native release, only what ships. `wasm-opt` is still not run.
