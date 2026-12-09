# CI's software GPU, trusted: a readback fails loudly, a failed frame leaves its evidence (stage 164)

0.5.1's first stage. Main's CI failed three ways on 2026-12-09 inside
lavapipe — Mesa 26.2.4 on `ubuntu-26.04`, the archive's `amd64v3` build
(`26.2.4-1ubuntu1~26.04.1`) — and never on Mesa 25.2.8 locally (455 runs,
0 failures):

- the bench job segfaulted in a lavapipe rasterizer thread while the
  courtyard suite's first `Headless::screenshot` made its shadow map
  (`ShadowMap3D::new`; runs 48335655584 and 48276877168), with no names
  for lavapipe's frames;
- `games/courtyard/tests/screenshot.rs` saw 21.3 % of its pixels differ
  (run 48326261984);
- `games/courtyard/tests/tv.rs` saw 0 % court green twice and 0 of 6400
  pixels change in 0.42 s (run 48321398486; its re-run passed). An
  all-zero picture both times would be what `read_rgba8` returned when a
  map failed — it logged, and the tests installed no logger, so nothing
  said so. The soaks below show that was not this failure: the frame
  was drawn wrong, not lost.

None of the three could be explained from what CI kept. This stage makes
CI keep enough to explain the next one, measured how often each happens,
and mitigates by those numbers.

- **A readback is a `Result`.** `fanalor_render::read_rgba8` returns
  `Result<Vec<u8>, ReadbackError>`: `Wait` (the poll failed), `Map` (the
  buffer would not map, or its range would not read), `NotMapped` (a full
  wait ended with the map neither done nor refused — `try_recv`, where a
  blocking `recv` could wait forever on a callback that never runs).
  Never a picture of zeros. `Headless::screenshot` answers
  `ScreenshotError::Readback`; the editor's `UiFrame::capture_viewport`
  and `capture_view_3d_inset` answer the error to the bridge, which says
  it; the bench's courtyard suite counts it a failure, not a skip and not
  a black frame timed as drawn. `tests/headless_readback.rs` destroys a
  device and reads back from it: `Err(Map)` (lavapipe, Mesa 25.2.8), with
  the device's uncaptured error logged as a game's device logs it
  (`context/errors.rs`). A device loss itself is stage 165's.
- **A failed GPU test leaves its evidence.** Three pieces, each where it
  belongs:
  - `fanalor_core::logging::init_captured` installs the engine's logger
    writing nowhere — `env_logger`'s filter, `info` or `RUST_LOG` — and
    teeing into the ring `logging::capture` reads (decision d099). A
    passing test stays quiet; a failing one has the lines to print.
  - `fanalor_testkit::Evidence` keeps a test's pictures and the line
    naming its adapter (`adapter_line`: name, backend, type, then the
    driver and its own version string — for lavapipe, Mesa's and LLVM's)
    and, asked, writes each picture as `<name>.png` with `report.txt`
    beside them: the adapter line, the files, then the log lines given.
    It empties the folder first (an earlier failure's files would read as
    this one's), turns a name into a safe file name, and never panics: it
    runs while a failure unwinds, and a file that would not write is a
    line of the report. The folder is `FANALOR_TEST_ARTIFACTS`, or
    `test-artifacts/` in the cargo target folder the test was built in
    (the nearest folder above the binary holding cargo's `CACHEDIR.TAG`,
    whatever layout cargo builds in). It lives in the test kit because it
    is test-only, and the log lines are handed to it so it needs nothing
    of `fanalor-core`: a crate's tests with no engine logger can use it
    as is.
  - The courtyard's `tests/support/witness.rs` ties them: a `Witness`
    installs the captured logger, `session::screenshot` shows it each
    shot and the adapter that drew it (`Headless::adapter`, the device's
    `AdapterInfo` once the first shot has made it), and dropped while
    the test panics it prints the report and writes the shots. `tv.rs`
    keeps `first` and `later`; `screenshot.rs` keeps what it drew
    (`drawn`) and the `reference`, instead of writing the drawn frame
    into the system's temp dir. `tests/witness.rs` forces a failure
    after two shots: 2 PNGs of the shot's size, exactly 1 `adapter: `
    line naming a driver, and the engine's own "headless adapter" line
    among the captured log.
  - CI's lavapipe step sets `FANALOR_TEST_ARTIFACTS` and, if the job
    fails, uploads the folder as `gpu-test-artifacts`. A crash (a signal)
    runs no destructor: the witness says nothing then, and the core dump
    is what is left (below).
- **Lavapipe's frames get names.** Ubuntu's debuginfod had none for
  `libvulkan_lvp.so`, and `ddebs.ubuntu.com`'s index lags the archive:
  on 2026-12-09 it listed `mesa-vulkan-drivers-dbgsym` 26.0.8 for
  `resolute-updates` and only `26.2.4-1ubuntu1` in its pool, not the
  runner's `~26.04.1` build. Launchpad keeps every build's debug package,
  so `.github/scripts/backtraces.sh` fetches
  `mesa-vulkan-drivers-dbgsym` of exactly the installed version from it,
  `amd64v3` first (what the runner installs) then `amd64`, unpacks it
  without installing, and uses it only if it holds the installed
  driver's build ID; gdb reads it through `debug-file-directory`, other
  libraries through debuginfod. The bench job's crash step and the soak
  run it, only on failure, and it never fails the step itself. Checked
  from the container: Launchpad serves the runner's exact
  `26.2.4-1ubuntu1~26.04.1` `amd64v3` package (124 MB); for Noble's
  25.2.8 the `amd64v3` URL is a 404 and the script goes on to `amd64`,
  whose package lays its files out as
  `usr/lib/debug/.build-id/<2 hex>/<rest>.debug`, where the script
  looks. On CI it found none: the soak's two crashes were in a
  `libvulkan_lvp.so` of build ID
  `ff17fe156e38b148af8a187822cf767640e7d10b`, which no Launchpad debug
  package the script tried for `26.2.4-1ubuntu1~26.04.1` carries. The
  likely cause, not a confirmed one, is the `amd64v3`/`amd64` split: the
  runner installs the `amd64v3` build, and the symbols that answered are
  the generic `amd64` build's. Lavapipe's frames stay unnamed for now
  (**Not yet**); the script says so in a warning and names the rest of
  the stack.
- **The web build has a size budget** (decided with the user). `cargo
  xtask web-size --budget FILE WASM` compresses the wasm at gzip's level
  9 (`flate2`, already in the tree through `png`; a pure-Rust encoder, so
  the check runs alike on every platform) and fails past the budget the
  file holds, naming the size, the budget and how far over; at the budget
  exactly it passes. CI's web job runs it on the sandbox player its first
  test built — `build.ron`, plain `release`, as the job sets
  `FANALOR_DIST_PROFILE` — against
  `crates/fanalor-player/web/size-budget.txt`: 6 863 507 bytes, today's
  6 536 673 (22 061 677 raw; `gzip -9` makes it 6 549 339, 0.2 % more)
  plus 5 %. A `dist` build is smaller and is not what the job builds.
  Raising the budget is an edit of that file with the reason in the
  commit (`docs/WEB.md`, "The size budget").
- **The soak, and the mitigation it decides.**
  `.github/workflows/gpu-soak.yml` runs the courtyard's `tv` and
  `screenshot` tests on `ubuntu-26.04` with CI's lavapipe, 30 times with
  the driver's defaults and 30 with `LP_NUM_THREADS=1`, every run counted
  and none stopping the loop; each failed run keeps its log and the
  witness's shots as an artifact, a crash its core and backtrace, and each
  variant ends with one line, "N of 30 failed". It runs by hand
  (`workflow_dispatch`) or on a push to a `ci/gpu-soak*` branch, so a
  change can soak before it merges; it is not a required check.
- **What the soaks found** (runs 48392153094, 48393843329 and
  48393853220, `ubuntu-26.04`, Mesa `26.2.4-1ubuntu1~26.04.1`, LLVM
  22.1.2; 30 runs of each variant a soak):

  | Soak | Defaults failed | `LP_NUM_THREADS=1` failed |
  | --- | --- | --- |
  | 1 | 2 of 30 (`tv` 2) | 0 of 30 |
  | 2 | 1 of 30 (1 crash) | 0 of 30 |
  | 3 | 4 of 30 (`tv` 3, `screenshot` 1; 1 crash) | 1 of 30 (`tv`, the crash) |
  | All | 7 of 90 | 1 of 90 |

  Every failed frame the witness kept is corrupted — washed out to near
  white, striped vertically, the HUD ghosted — and none came with a
  readback error or an engine warning: lavapipe's rasterizer drew it
  wrong, and the readback read what was there. Both crashes of soak 3,
  one in each variant, are a SIGSEGV inside `libvulkan_lvp.so` at the
  same address in the library (low bits `0x7e40b`), in the same build:
  one crash site, with or without rasterizer threads.
- **CI runs lavapipe single-threaded, as a mitigation.** One rasterizer
  thread cuts the failures from 7 of 90 to 1 of 90 but does not remove
  them, and the crash is the same either way, so it works around a
  driver fault rather than fixing anything of ours. `ci.yml` sets
  `LP_NUM_THREADS=1` on the step the soaks measured, the courtyard's
  frames on lavapipe; the editor's bridge steps and the bench job keep
  the driver's defaults (neither was soaked; the bench compares base and
  head under the same setting either way). A failure that remains there
  is read as a lavapipe flake until its evidence artifact — the shots,
  the report, a backtrace — says otherwise.

**Not yet**:
- The report to Mesa: the corrupted frames (shots and soak counts in
  hand) and the crash at one address in both variants. Named frames for
  the crash are blocked by the debug-symbol gap: no package found carries
  the runner's build ID (the `amd64v3` build, the likely cause above;
  Launchpad does list an `amd64v3` debug package of the version, 124 MB,
  whose build IDs are the next thing to check), so the report goes with
  the build ID and the offset unless a matching package turns up.
- The witness in `fanalor-render`'s and `fanalor-core`'s headless tests:
  in CI they run before lavapipe is installed and skip, so the courtyard's
  are the only headless GPU tests that draw there (the editor's bridge
  tests draw through a window and answer through the bridge).
  `Evidence` is in the test kit for them when they do.
- A report from a crashed test: a signal handler printing the ring is not
  async-signal-safe, so a crash leaves its core dump and exit status only.
- A size budget for the games' web builds and for `dist` builds: only the
  sandbox player's `release` wasm is held. `wasm-opt` is still not run
  (d154).
