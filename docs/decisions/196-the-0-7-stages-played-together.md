# The 0.7 stages played together (stage 196)

Each 0.7 stage (187–195a) was reviewed alone; this pass played the whole
before the release, as stages 162, 172 and 186 did before it: 0.6.6 and
0.7 measured and drawn side by side, every effect in one scene at each
quality, the workspace suite, the editor, the samples alone and on real
UDP, the web builds and the guide. It found no bug in the engine. What it
leaves in the tree is the scene with everything in it, as a test
(`crates/fanalor-core/tests/all_effects3d.rs`), and a browser test that
waits for a slow machine.

- **Played.** On the container's lavapipe (`LP_NUM_THREADS=1`, decision
  164), under Xvfb:
  - `cargo test --workspace --no-fail-fast` with `FANALOR_REQUIRE_GPU=1`:
    5977 passed, none failed, none skipped for want of an adapter, 44
    `#[ignore]`d. Of those, the editor's 14 suites that launch it, the
    off-screen renderer's and the platformer's `hot_reload` were run and
    passed.
  - *All of 0.7 in one scene*: a ground of layers, the sun, a lamp and a
    spot that cast, a scorch, a ring and footprints, fire, smoke, sparks
    and dust, ambient occlusion, a material that sways and one that
    dissolves, a sky and fog, a minimap on a screen, a panel of UI, and 2D
    over it. At each quality; the quality changed while it plays; over a
    lost device; left and come back to by `load_scene` and `change_scene`;
    with its picture, material and settings saved under it; in the two
    halves of a split screen; and for four minutes of play. Seven tests, on
    a device that fails on a validation error. Once by hand besides: a
    decal that shows the minimap that sees the decal, viewports of 1×1 to
    480×270, 120 combinations of `msaa`, `anisotropy`, `lamp_shadow_tiles`,
    `decal_limit`, `shadow_resolution` and `ambient_occlusion`, an
    orthographic camera, a near `far`, 3D drawn over 2D, no light and no
    camera: no error and no warning.
  - *An hour of play, compressed*: the courtyard with its bot for 216 000
    ticks, drawn every two seconds, the quality changed every five minutes:
    134 entities throughout, and the same GPU resources at each visit to a
    level. At one quality the process stayed at 308 MB for 100 minutes of
    play. Changing it takes some once: 361 MB after the hour, and over 900
    changes 364–368 MB.
  - *0.6.6's scenes in both versions*, 960×540, compared pixel by pixel:
    the 2D scenes and `mixed3d`, `models3d`, `shapes3d` and `skinned3d` are
    bit for bit the same. What differs to the eye is where surfaces meet
    (occlusion: 0.45 % of the courtyard's pixels by more than 8 of 255,
    0.01 % with it off) and textures far away or cut out (their smaller
    levels); `ui_panel3d`'s and `sprites3d`'s edges differ by less than the
    eye sees. "Coming from 0.6" in the guide says both. 0.6.6's courtyard, code and
    files, built on 0.7 with no change to its source; `migrate` rewrote
    three files and its tests passed.
  - The player on the 22 scenes of `assets/scenes`; the five samples as
    their own binaries; the courtyard by hand with real keys and a real
    mouse: run, footprints and dust, the options screen, the quality set to
    low there, drawn and saved.
  - On real UDP with `--bot`: the arena hosted with a client (33 zaps) and
    on `arena-server` with two (36), the courtyard the same (8 tags, 7).
  - The editor over its bridge. On the courtyard: a decal, a lamp with
    shadows, a fire and a box spawned, undone, redone and played, occlusion
    turned off and on again in the render settings, and two clients played
    beside it. On `new-game`'s 3D game: a decal, a lamp, smoke and the
    ground that ships spawned, played and undone; its 2D game opened, played
    and stopped. Both passed `fmt`, their tests and clippy.
  - `new-game --standalone` with `--engine-path`, in 2D and in 3D, each in
    a folder of its own: `fmt`, build, tests, clippy, `migrate --check` and
    its editor's `tests/play.rs`; the 2D one packaged by `dist`. Fanalor
    Hub's end-to-end test: a 3D project on a git tag made, built, opened and
    hot-reloaded. Its longer one, two projects and an upgrade, was not run.
  - The web builds and the 33 browser scripts of CI's list, each on the
    backends it names (SwiftShader): all passed, `pointerlock.mjs` after the change
    below. `cargo xtask guide` (22 blocks) and `migrate --check`.
- **Found and fixed.** *`pointerlock.mjs` failed on a busy machine*, as it
  had once in stage 186, where why was not found. On WebGPU over a software
  adapter with every core taken, the game's next tick, which reads the lock
  back, came 6.5 to 11 s after the click; the script waited 5. It waits up
  to 30 s for the same answers: with the cores taken it failed three times
  of three before and passed three of three after.
- **Measured, not changed.** The benchmarks of v0.6.6 and of 0.7, both with
  the `bench` profile and the same flags, three rounds by turns on a machine
  whose times double from one run to the next. Of the 68 both have, four
  read past their threshold (`interest/grid` and `per-pair` with 64 clients,
  `interest/server-frame`, `keyframes/advance/100-playing-3d`); ten more
  rounds of those put each within 4 %: noise. 20 are new. The frames, 640×360,
  one thread of a software rasterizer, the best of three:

  | | v0.6.6 | 0.7 | |
  |---|---|---|---|
  | 2D, `sandbox` | 4.08 ms | 4.02 ms | −1.7 % |
  | 3D, `mixed3d` | 42.3 ms | 59.2 ms | +40 % |
  | the same, `ambient_occlusion: (enabled: false)` | 43.5 ms | 45.8 ms | +5 % |
  | `courtyard_frame`, high | 115.6 ms | 176.2 ms | +52 % |
  | … medium, low | | 138.6, 77.2 ms | |

  So a 2D game pays nothing. A 3D game that uses nothing new pays ambient
  occlusion (stage 193), on by default at high, and next to nothing without
  it: the 5 % is within what this machine's runs differ by. The courtyard
  is another sample now (occlusion, a ground of layers, a torch), so its
  line compares two scenes; 0.6.6's own, drawn by 0.7, took 160–181 ms, and
  125–139 without occlusion, against 110–139. A software rasterizer pays for
  each pixel read, so a GPU's share is another; none was at hand.

  The web builds (`release`, `gzip -9`) against stage 186's, which an older
  compiler made (Rust 1.101 since 0.6.3, and smaller for it):

  | | 186 | 196 | raw | gzipped |
  |---|---|---|---|---|
  | courtyard | 23 420 728 (6 968 282) | 24 248 399 (7 258 720) | +3.5 % | +4.2 % |
  | platformer | 23 422 397 (6 950 195) | 23 956 463 (7 159 478) | +2.3 % | +3.0 % |
  | arena | 23 309 836 (6 938 142) | 23 790 224 (7 140 938) | +2.1 % | +2.9 % |
  | sandbox player | 22 885 820 (6 831 171) | 23 342 494 (7 026 472) | +2.0 % | +2.9 % |

  CI's `web-size` reads the sandbox at 7 015 444 bytes of its 7 213 978:
  198 534 to spare.
- **Seen, not changed.** `default.render.ron` is read once for each part
  that wants a line of it, and each says "render settings from …": three at
  a start and a fourth with the first 3D frame, one more than 0.6.6, so a
  file that will not parse is warned about as often. With two players
  and their footprints on it the courtyard's ground is reached by 17 decals,
  one more than the 16 a mesh takes; the log says so once. Which one is
  left off, and whether it shows, was not looked at. Two runs of one scene may differ in a dozen pixels by a step or so
  where a lamp's shadow is given another tile. The editor's Game view is
  tinted blue while it plays, as it was, which changes the colours a torch
  is judged by; its `screenshot` is not.
- **Not yet**: seen on a real GPU, on ANGLE over Direct3D 11 (WebGL2 on
  Windows, decision 190's open question), on Windows or macOS, on a phone,
  or heard: the container has none of them, nor the Android NDK. The rest of
  0.7's are in each decision's own (188–195a).
