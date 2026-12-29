# After 0.6.4 — where to pick up

Working file. It holds what is next and what the user still has to
decide; what 0.6.0 built is in `changelog/0.x/0.6/0.6.0.md` (with
"Migrating from 0.5"), the README's 0.6.0 paragraph and roadmap rows
173a–186, and `docs/decisions/` 173a–186; what 0.6.1 to 0.6.4 fixed and
added is in `changelog/0.x/0.6/0.6.1.md` to `0.6.4.md` and the README's
paragraphs for each. Rewrite it when 0.7 starts; delete it when nothing
here is open.

## 0.6.4: done

A patch with no stages, as 0.5.2, 0.5.3 and 0.6.1 to 0.6.3 were: what a
game asked for, the API kept and only added to (decision 173b). Each is
a pull request with its changelog fragment:

- **#278** (`fix/predicted-entity-in-the-past`): a predicted entity is no
  longer drawn in the past on a frame with no fixed step in it; what a
  snapshot says of it waits for the step that replays the inputs since
  (decision d139, extended).
- **#279** (`feature/hidden-text-field`): `UiHiddenText`, a mark beside a
  text field that shows a sign for each letter (decision d171).
- **#280** (`feature/surface-textures`): a surface material has eight
  textures of its own; one of four binds what it did (decision d169).
- **#281** (`feature/close-requested`): `tick.close_requested()`, one last
  frame as the window closes (decision d170).
- **#282** (`feature/screen-in-points`): `tick.ui.screen()` and
  `tick.ui.pixels_per_point()` (decision d168, extended).
- **#283** (`fix/persistent-prefab-instances`): a scene change syncs only the
  prefab instances it brings, a `Persistent` entity keeps its children
  when what brought it goes, and a replication client's level is synced
  before it is set aside (decisions d086, d137 and d151, extended).
- **#284** (`fix/mesh-collider-without-bodies`): a 3D mesh collider is solid in a
  world with no 3D body, built by the query that meets it (decision d172).

The release PR, from `release/0.6.4`, is the version bump, the changelog,
the README, the bug template, the site in both languages, the guide's
standalone tag and this file. CI's `semver` job compares it with
`v0.6.3`.

**By hand, the user's:**

- **The tag `v0.6.4`** on the commit whose CI on `main` is green, bench
  included, and the GitHub release on it: short notes in English (a
  paragraph, then **What's new**, from 0.6.2 on; RELEASE.md §3), the
  release's file linked at the tag
  (`…/blob/v0.6.4/changelog/0.x/0.6/0.6.4.md`), saying the API is kept.
- **Fanalor Hub on the release**: publishing it runs
  `.github/workflows/hub-release.yml`; check both archives
  (`fanalor-hub-v0.6.4-windows-x86_64.zip`,
  `fanalor-hub-v0.6.4-linux-x86_64.tar.gz`) are attached and its run is
  green.
- **Branches to delete** once 0.6.4 is out: the release's own
  (`fix/predicted-entity-in-the-past`, `feature/hidden-text-field`,
  `feature/surface-textures`, `feature/close-requested`,
  `feature/screen-in-points`, `fix/mesh-collider-without-bodies`,
  `fix/persistent-prefab-instances`, `release/0.6.4`), 0.6.3's
  (`feature/server-transport`, `fix/clippy-new-stable`,
  `feature/measure-text`, `feature/clipboard`,
  `perf/query3d-broad-phase`, `release/0.6.3`), 0.6.2's
  (`fix/scene-open-syncs-prefabs`, `perf/skin-joints-cached`,
  `feature/game-close`, `fix/far-loops-free-voices`,
  `feature/options-language`, `feature/material-vertex-offset`,
  `fix/test-port-races`, `perf/bench-interest-layout`,
  `fix/streaming-walk-test`, `release/0.6.2`), 0.6.1's
  (`fix/capsule-box-diagonal`, `fix/hub-first-user`,
  `fix/hot-reload-windows`, `fix/template-ci-disk`, `release/0.6.1`),
  and the ones merged into `main` before them, 0.6.0's included:
  `release/0.5.1`–`release/0.6.0`, `feature/173a-api-cleanup` through
  `feature/186-dogfood`, `fix/165-device-lost` through
  `fix/169-names`, `feat/170a-touch-input`, `feat/170b-phone-templates`,
  `feat/171-courtyard-phone`, `feat/release-checklist`,
  `fix/courtyard-lobby-phone`, `fix/device-recovery`,
  `fix/hud-scale-runtime`, `fix/new-game-reserved-names`,
  `fix/phone-hud-sound`, `fix/touch-pointer-zones`,
  `fix/web-phone-layout`, `perf/release-profile`, `ci/164-gpu-trust`,
  `ci/gpu-soak-mesa`, `ci/mesa-26-3`, `ci/pages-demo-cache`,
  `docs/changelog-split`, `docs/claude-md-0.6`, `docs/conventions-audit`,
  `docs/phone-tried`, `docs/spec-0.5.1`, `docs/spec-0.6`,
  `docs/status-0.5.1-debt`, `docs/status-hub-ux` (52 of them ancestors
  of `main` on 2026-12-22). About 140 more are not ancestors of `main`:
  branches from before the history was rewritten, squash merges and
  experiments (`feature/ecs` …, `feature/3d-149` …, `cursor/*`,
  `release/0.5.0`, `fix/windows-hardware-pass`); each is the user's to
  read before deleting.
- **Hot reload on Windows** (#244, #246), on a real Windows machine with
  0.6.1 or later: an editor opened from the Hub, a game edited while it
  plays, a `git pull` that relinks the editor and then a reload, Play
  after a reload, and the Game menu's retired-copies line. 0.6.1's tests
  ran on Linux; #244's Windows behaviour rests on cargo's `--lib`
  semantics, checked in a scratch workspace. The developer of the game
  that found it checks it.
- **Copy and paste** (decision d166) on Windows and on macOS, compiled
  and not run by hand, and in Safari and Firefox: a text copied in
  another program and pasted in a game's text field, and back.
- **Closing the window** (decision d170) on Windows, on macOS (its cross,
  and Quit, which arrives another way) and on Wayland: a game that saves
  in `tick.close_requested()`, closed by its cross, by Alt+F4 and from the
  task bar, shown and minimised, finds its last frame saved in the next
  run. By hand it ran on X11 and in Chromium alone; Safari, Firefox and a
  phone are untried too.
- **A hidden text field's input method** (decision d171) on Windows, macOS
  and Wayland: a password typed with a dead key and with an input method
  on, and the next field taking the focus while something is composed.
- **Fanalor Hub's Browse…** on Windows and on a Linux desktop (the
  portal, and `zenity` without one); the tests drive a stand-in dialog.
- **The plain standalone form on the published tag**: `cargo xtask
  new-game my-game --standalone ../my-game` with no `--engine-path`
  builds from `v0.6.4` (decision 184's Not yet: CI builds a standalone
  game by path only).
- **The phone** (RELEASE.md §4): the courtyard on the Android phone in
  Brave (as on 2026-12-13) and an iPhone in Safari, decision 171's
  items 1–7, now with 0.6's taps — the TV switched on by a tap (178),
  the door panel's Open and Close pressed by a thumb (179b; from the
  screen's top-left quarter, the right half being the look zone, decision
  186), a tagged player falling (177b); the templates' phone controls
  (170b). Still open from 0.5.2 and 0.5.3:
  - *an iPhone at all*, on the hosted page: each game's box whole in
    portrait and landscape under the header, the HUD readable at its
    shrunk size, the courtyard's footsteps over the fountain, breakout's
    bricks breaking on every hit, 171's items 1–6;
  - *the lobby on a phone* (171's item 8): a local networked courtyard,
    a `courtyard-server` on the LAN and the phone at
    `?join=ws://HOST:7778` — the room whole in landscape, portrait and
    turned between, Ready and Start pressed by a thumb at once, Leave
    and the menu whole;
  - *the pointer against the stick* (170a), on that lobby: a thumb set
    in the stick's quarter and slid over buttons presses none; a tap
    presses once; a second finger taps once while a thumb holds the
    stick; a tap off the name field ends the typing and steers nothing;
  - *the networked courtyard* (171's item 7), a `courtyard-server` on
    the LAN beside a desktop player.
- **The pad line** (171's item 9), on a desktop or a pad paired to the
  phone: the first stick push or button turns the help line to the
  pad's, a key turns it back, a touch to the touch line.
- **The HUD size slider** (decision d159) by a person, on a desktop: the
  platformer's pause menu (Escape or a pad's Start), Options, Display —
  the HUD grows and shrinks at once, and the size is back on the next
  run, kept in `Settings::ui_scale` (173a). A phone cannot open that
  menu by touch (d159's Not yet).
- **A real GPU's loss** (decision d158): the windowed recovery was
  checked under Xvfb on llvmpipe only; a real driver reset (a Windows
  TDR) under the editor and the player has not been tried — now with
  183's thumbnails, read back from disk after a rebuild.
- **The editor on a real GPU**: a 2D and a 3D project; 0.6's own —
  Create ragdoll on a skinned model, a variant from a model's tile, Open
  in context, the asset browser's thumbnails on a big folder, snapping
  (Ctrl+Shift drag, End, V).

## Next: 0.7

Planned, not specified: **0.7 is visual quality** — post-processing
(bloom, ambient occlusion, tone mapping), decals and 3D particles. Its
spec is written first, after a look at Godot, Unity, Unreal and Bevy,
and shown to the user before any stage starts. **Mipmaps for textures**
suit it: a game asked for them, and for texture arrays, beside d169's
eight textures, and both are larger than a patch (below, under Surface
textures). **0.8** is big worlds: a 3D navigation mesh, LOD, occlusion
culling and terrain. Issue #250's second idea, one palette for the skins
that share a root, is below under Skinning; it can wait for a game that
needs it.

## Carried Not yets

Each is in its decision's **Not yet**; these are the ones a user is
likely to meet. 0.6 closed three of 0.5.3's: the thumbnails' order
after a rebuild is pinned (183, `headless/recovery_tests.rs`),
`continuous.rs` is split with the bench profile measuring it (173b),
and `UiSettings` is folded into `Settings` (173a).

- **UI scaling** (decisions d155, d159): the options panel does not fit
  every screen — the HUD size slider stops at 115 % for a 1280 × 720
  window, and a phone's 540-point landscape screen overflows it at
  100 % already.
- **The changelog** (decision d156): the site's changelog pages and the
  GitHub release notes are written by hand from the release's file; a
  fragment's words are checked only by a reviewer; a backport (a 0.5.4
  after 0.6.0) is refused by `changelog release` and written by hand.
- **A lost device** (decisions 165, d158): a loss during the stores'
  rebuild, after the new device's first poll, panics on the strict
  headless device (only a loss before the install is pinned), and the
  poll that first meets a driver's own loss can still panic inside wgpu;
  a lost WebGL2 context (`webglcontextlost`) is not handled (no callback
  in wgpu's GL backend); the windowed recovery path has no test (no test
  drives the winit loop); a GPU emitter's particles, a pick in flight
  and a render texture's last picture start over.
- **Models** (decision 166): loading off the frame thread; a server
  still copies a model's embedded images and charges them to
  `Limits::image_bytes`, so a heavily textured model can be refused on a
  server for images it never draws; a refused `install_images` waits for
  the file to change.
- **The editor's game view** (decision 167): a finger is still read in
  the window's pixels; paused or on the scene view `Input::screen` is the
  window's size; a game's saves go to the editor's folder. Started with
  `--game` and no scene, the editor opens an empty scene, not the game's
  first scene (decision 172), and Fanalor Hub opens every project so
  (decision 186: the game names its first scene in code, not in
  `build.ron`).
- **Names** (decision 169): a client calls a listen server's own player
  "the server", seen again in stage 172's logs; a peer's name is a
  number, not its lobby name.
- **Touch** (decisions 170a, 170b, 171): no on-screen drawing of touch
  controls (an engine control component was 0.5.1's non-goal, and 0.6's
  spec kept it out); the UI's pointer is one finger, so two buttons are
  not pressed at once; the courtyard's lobby's text fields cannot be
  typed in on a phone's browser — winit 0.30's web backend raises no
  soft keyboard (`set_ime_allowed` does nothing there), so a phone joins
  by `?join=` and presses the room's buttons; the 2D template's camera
  does not follow and its floor ends; no short hop, buffered jump or
  coyote time. A finger cannot press a world panel (`UiPanel3D`) inside
  a touch zone: the zone takes it (decision 179b), so the courtyard's
  door panel is pressed by touch only in the screen's free top-left
  quarter (decision 186).
- **Conventions** (decision d157): one concept per file, names, the
  dimension suffixes, the error shape and comments that explain why are
  a reviewer's; `print` and `unwrap` are read line by line, not as
  syntax, so a macro that prints or an `unwrap` behind a helper is not
  seen; integration tests over 400 lines are unchecked.
- **Benchmarks** (decisions d150, 173b): the regression check still
  measures the linker as well as the engine; one codegen unit and thin
  LTO took the layout effect out here, and CI's runners are the judge.
- **CI** (decision 164): `fanalor-render`'s and `fanalor-core`'s
  headless GPU tests run in CI before lavapipe is installed and skip
  there (the courtyard's frame tests draw); only the sandbox player's
  wasm has a size budget, and `wasm-opt` is not run; CI's Mesa comes
  from the kisak-mesa PPA until the runner image ships 26.3 or later,
  when the PPA goes and the version check stays. The web test
  `pointerlock.mjs` failed once on WebGPU beside a second Chromium and
  passed alone three times (decision 186): load-dependent. The sandbox's
  wasm is 4 744 bytes under its budget, built with Rust 1.101 as CI
  builds it (29 105 at 0.6.3, `docs/WEB.md`); syncing a client's level
  records (#283) is the most of what grew. The compiler is most of what
  room there is: a local build with an older Rust reads over the budget
  (1.97 makes some 6 882 650 bytes of 6 863 507), so measure with CI's.
  The next growth will need the budget raised on purpose, or bytes saved
  first. CI's Rust floats on
  `stable`: 1.101 arrived in the middle of 0.6.3 and its clippy broke
  `main` (#273); pinning it is undecided (below).
- **The API** (173b): older event records (`CollisionEvent2D`/`3D`,
  `JointBroken2D`/`3D`, …) stay exhaustive; structs games do not build
  (`Settings`, `RenderSettings`, `SolverParams`, `Limits`, …) have no
  setters; `CUSTOM_TEXTURES` stays 4 and the textures past it go through
  `_with_more` calls, which 0.7 can fold into one array of eight (d169);
  a patch after a minor's break has landed on `main` cannot be cut from
  `main` (RELEASE.md has no branch-off-the-tag steps yet).
- **Clip events** (175): points only, no notify states; one string
  argument; only a sound built in; not replicated; no bridge command.
- **IK** (176): no chains (FABRIK, CCD), no twist or joint limits, no
  foot angle to the ground, no IK in the editor's preview; a foot's
  target jumps to a new step's height in one frame.
- **Ragdolls** (177a, 177b): switching off snaps to the clip (no blend
  back, no get-up), no partial or powered ragdolls, not replicated (each
  end falls its own); Create ragdoll guesses bones (no humanoid map);
  a listening host's own screen shows no fall in the courtyard.
- **Picking** (178): 3D colliders only — no 2D picking, no drawn mesh
  without a collider, no drag events, no bubbling up the hierarchy.
- **World UI** (179a, 179b): no pad navigation into a panel, the IME
  window placed for HUD fields only, a panel in a merged side world not
  drawn, no mipmaps for a far panel.
- **Snapping** (180): a skinned mesh met in its bind pose; no BVH for big
  meshes; no edge or midpoint snaps; no MCP tool for `snap_3d`.
- **Side worlds, variants, context** (181, 182): in context only in the
  3D view; a side world is a copy and does not follow edits made below
  it; a merged world's own lights are not drawn.
- **Thumbnails** (183): a readback waits a frame; a long sound decoded
  on the frame its tile is drawn; stale pictures stay on disk until the
  cache's 64 MB cap; one view per kind.
- **A game of its own** (184): upgrading is the tag edited by hand (or
  the Hub); no Windows or web CI job for a standalone game.
- **Fanalor Hub** (decisions 185, 186): old build folders are never
  cleaned; no prebuilt engine download; no macOS
  archive. Open starts the editor on an empty scene (above); the Hub is
  an `App` and opens an audio stream and reads an input map, sorting
  layers and render settings it never uses; its crate count is cargo's
  estimate until the build ends.
- **Fanalor Hub, by its first user** (decision 185, "Names and
  folders", 0.6.1): the Browse… dialog is not parented to the Hub's
  window (a parent needs the window's raw handle, which `UiFrame` does
  not hand out, and a new field there would change a published API in a
  patch); a portal that fails slowly, or answers its error code, reads
  as a cancel and is not said (`docs/api-notes/rfd.md`).
- **Hot reload** (decision d109, 0.6.1):
  - `split-debuginfo = "unpacked"` on Linux, which would make a debug
    game's retired copy a few MB instead of ~180 MB, changes the dev
    profile for the whole workspace and what debuggers read, so it is a
    decision of its own;
  - editors of 0.6.0 and 0.6.1 sharing the temporary folder's
    `fanalor-games/` (on Windows, the fallback's name; on Unix 0.6.1's
    is per user, `fanalor-games-<uid>`, `0700`, its owner checked)
    remove each other's copies;
  - a game that runs a network session of its own, not the editor's
    network play, is still swapped in at once, and its players lose
    their owners (`NetOwner` is a session's);
  - a pause pressed in the very frame a session was told to end still
    loses the peers' leaves; any other pause parks the rebuilt game
    until Play resumes (`game/waiting.rs`);
  - from #249's own notes: the network play restart on reload is pinned
    by `games/arena/tests/reload_netplay.rs` but the editor's window
    around it was checked by hand only; the MCP `run_cargo` pair build
    still builds executables, so on Windows with the editor open cargo's
    own error goes back to the client; commit `5f9a0daa` does not build
    alone (history is not rewritten).
- **3D physics** (0.6.1, #245): parry's EPA can still answer wrong for a
  pose where it fails in both orders at once; no walk found one. The
  weakness could be reported upstream.
- **A replicated level's prefab instances on a client** (decision d137;
  0.6.4 brings them in step before they are set aside, which closes
  #253's): the level's records are synced in the one frame its load ends
  in, not a unit at a time; a prefab saved while a client plays does not
  reach the instances of the level still set aside; a replicated part
  whose instance's root is *not* replicated is set aside as the level
  saved it.
- **Prefab instances** (decision d086): what a tick changes on an instance
  is not recorded as an override, so a prefab saved while the game plays
  puts every instance of it back to the file, a `Persistent` one the game
  changed included (kept on purpose in 0.6.4); a part moved out of its
  instance comes back at the next sync; a root a variant's base gains
  later is not added to the variant, and a base's edit to its root's
  rotation or scale does not reach it.
- **Streamed regions** (decision d151): a region's state does not survive
  its unload, saving it is the game's; the assets it loaded are not freed.
- **Prediction** (decision d139): `predict` is for every fixed step, and a
  game that calls it in one of two sees the past in the other; one that
  takes its corrections itself (`take_correction`) has nothing held back;
  what only the server writes on a predicted entity is seen a frame or two
  later than before; a misprediction snaps, with no smoothing on screen;
  no rollback of the whole world.
- **Skinning** (decision 155, #250): one palette for the skins that
  share a root (a character's pieces of equipment), posed and uploaded
  once — each piece still makes its own, which is what is left of the
  1.1 ms; finding again only the skins under what changed — any change
  to the hierarchy finds every skin's joints again that frame; every
  skinned mesh posed every frame, still or not.
- **The engine's words** (decision d161): the lobby screen is English
  still — the same shape fits it, a stage of its own.
- **Quitting** (decision d162): the options screen has no Quit row (a
  game adds its own button; on the web it should not have one); no test
  runs the editor's half end to end — the two lines in `Editor::ui` that
  answer a quit with `stop_play`, and `netplay::step`'s drop of a client
  that quit, are not run by a test.
- **Closing the window** (decision d170): a tick is told and cannot refuse
  (a "leave without saving?" prompt, `tick.cancel_close()`), which only an
  egui UI's `with_close_guard` does; a process ended by a signal or by the
  Windows session ending tells no one; a dedicated server's `shut_down`
  tells its clients, not its game; the editor closing does not tell the
  game in Play; a page left by a link or the back button may be kept, and
  a phone may end one in the background, with nothing said, nor is a tick
  told that its page goes to the background. The event loop's few lines
  that reach the last frame are not run by a test.
- **Voices** (decision d163): no `priority` on `AudioSource` and no
  limit on voices per clip; a voice the mixer stole from (or refused to)
  a scene source still in earshot is not taken back until the source
  passes 1.1 times its range and returns (the mixer does not say when a
  voice ends); `play_at` one-shots are not virtualised; far sources'
  places are checked every frame.
- **Moving vertices** (decision d164): no normal hook; no per-instance
  values or margin for the hook; no motion vectors; the editor's preview
  sphere is drawn at time 0, not animated or framed by the margin; CPU
  queries (picking by collider, snapping) do not follow the offset.
- **Surface textures** (decision d169): eight of a material's own take all
  sixteen a fragment stage has, so an engine texture still to come there
  (point-light shadows, a reflection probe, a cookie) must share one that
  is there; no texture arrays (a new kind of texture in the material's
  file, a break: a minor's work); no mipmaps, so a fine ground shimmers
  far away (it changes every 3D picture: 0.7's, or a setting off by
  default); no sampler of a texture's own (clamped, nearest); a sprite
  material still has no texture but its sprite's.
- **Mesh colliders** (decision d172): a query of the past (`Rewound3D`)
  meets a mesh scaled since only where a step built it at that scale; a
  box or a hull that cannot be built is silent in a world with no body
  (the inspector says it); the first query pays for building all the
  level's meshes at once, about 15 ms for one of 20 000 triangles in a
  test build; a mesh whose model a tick is the first to name is solid
  from the next tick.
- **3D queries** (decision d165): what was written since the last query
  is measured again by the next, so a `query_mut` over `Transform3D`,
  `Collider3D` or `Parent`, a move of what every collider hangs under,
  or one `PhysicsWorld3D` asked about two worlds in turn costs about
  what every query did before 0.6.3, and up to three times it where the
  colliders jumped past their own size, as under a teleported root. The
  guide's physics page says how to keep it to once a tick.
- **2D queries** (decision d165): they have the cost far colliders gave
  3D — 800 far boxes make a 2D move 41 µs against 0.4 alone. They take
  `&World` and nothing else, so a tree has nowhere to be kept without
  new API: a minor's. The log of writes serves 2D as it is.
- **The clipboard** (decision d166): in a browser no Paste button
  (`text()` is `None` there), no copy on a page not served over `https`,
  and a copy only shortly after a gesture; Safari and Firefox untested;
  the Windows and macOS halves compiled and not run by hand, and a read
  has no deadline there; no primary selection on X11, no context menu on
  a field, no Paste key drawn for a pad or a touch screen. On Wayland,
  losing the last keyboard with something copied can close the game:
  `smithay-clipboard`'s race, seen 4 times in some 700 tries, and the
  fix is theirs.
- **Transports** (decision d167): no encrypted transport in the engine
  (a key exchange, a server identity the client can check, a replay
  window, all inside the web's size budget); no fragments smaller than
  1024 bytes, so a transport carries 1050 at least, until the next
  protocol version; LAN discovery and a WebSocket's handshake are not
  wrapped.
- **Bursts of messages** (`fanalor-net`, older than 0.6.3): a flush may
  send 64 packets (`max_packets_per_flush`) while an ack covers 33, so
  sustained bursts can answer `ChannelFull`.
- **Measuring text** (decision d168): no element that fits its own text
  (`UiFitText`, designed there, waits for a second game to ask); a rich
  text in the world is not measured at its own `pixels_per_em`; where a
  letter is — a caret's stop, a link's box — is not answered. Nor has
  `tick.ui` an element's rect: a game lays the UI out itself at
  `tick.ui.screen()` (`UiLayout::from_world`), a whole layout a call.
- **Hidden text** (decision d171): no secure event input on macOS, and
  X11's candidate window shows what is composed; no role for a screen
  reader (the UI has no accessibility tree); no on-screen keyboard on a
  phone's browser, for any field; no warning for Caps Lock, and the button
  that shows the text is the game's to make; the text is not wiped from
  memory.
- **Seen in 0.6.2's CI and release pass**:
  - `batch/upload-fresh`'s bench threshold is too tight on lavapipe;
  - `ui/panels-20` is bimodal per process: ~445 µs or ~800 µs on the same
    binary, on both sides of a comparison, with ASLR off too (measured
    locally 2026-12-23); it failed #266 once at +50 % and passed on a
    re-run. Cause not found: possibly per-process hash seeds
    (`controls.rs`, `follow.rs` and `theme/apply.rs` use `HashMap`) or
    CPU placement;
  - the netplay round-trip bound is flaky under load;
  - stale streaming reads behind the anchor hold in-flight slots.
- **Seen in 186, older**: the editor logs egui's "widget rect changed
  id between passes" around play, stop and the prefab bar (decision
  162); `cargo xtask guide` leaves the guide's `games/my-game` and
  `games/my-3d-game` behind, as a reader following it would.

## Open questions for the user

- **A finger on a world panel inside a touch zone** (decision 186):
  should a finger that lands on an interactive `UiPanel3D`'s control
  take it from the zone, as 170a lets a HUD control? It reverses 179b's
  pinned test, so it waits for the user's call.
- **CI's Rust**: pin the toolchain, and move it on purpose, or keep
  floating on `stable` and meet each new clippy when it arrives, as
  1.101's in 0.6.3 (#273)?

## How a release is built

Carried over from 0.5's spec and kept through 0.5.1's and 0.6's; the
specs are deleted now that their decisions are in `docs/decisions/`. A
patch with no stages, as 0.5.2, 0.5.3 and 0.6.1 to 0.6.4, has no spec:
its pull requests carry their changelog fragments, and the release
assembles them.

- **A spec per release** in `docs/superpowers/specs/`: goal, non-goals,
  the rules every stage follows, the stages with their acceptance points,
  and how they are executed. Deleted once the release ships and every
  decision in it is a file in `docs/decisions/`.
- **Each stage ends with**, in the tree: code and tests, every acceptance
  point a test with a number in it (a tolerance, a pixel, a millisecond);
  its decision `docs/decisions/NNN-slug.md` with its ARCHITECTURE.md
  index line and a **Not yet** list, and the overview edited when the
  stage is 3D; a README roadmap row; the guide chapter updated (new
  `<!-- ci -->` blocks pass `cargo xtask guide`); inspector, file-format
  and registry support for every authored component, `docs/MCP.md` when a
  tool or a bridge command changes; a `fanalor-bench` suite for a new hot
  path; every new field `#[serde(default)]` and `cargo xtask migrate
  --check` clean; `docs/WEB.md` when the web build's abilities change;
  `cargo fmt`, the touched crates' tests and workspace clippy clean.
- **Execution**: from 0.6 (decided 2026-12-14), independent stages run
  in parallel, at most 3 at a time, each in its own worktree, branch and
  `CARGO_TARGET_DIR`; the spec's "Execution" says which wait for which.
  Before its PR a stage merges `main` (never a rebase) and reruns its
  tests; PRs merge one at a time. For each stage, an implementer builds it
  and commits; a reviewer starting cold reviews its commits against the
  spec, the decisions and CLAUDE.md; findings go back to the implementer;
  then its PR. Mechanical stages suit a cheaper implementer,
  stages that design under uncertainty the strongest (CLAUDE.md, "Models
  and delegation").
- **Stops**: a stage whose robust version turns out much larger than the
  spec says stops and asks rather than cut a corner or grow.
- **Sizing**: a stage is one implementer session; one that will not fit
  splits at a named seam with a letter suffix (`153a`, `153b`), and its
  README row follows.
- **A dogfood pass** before each release plays everything together, as
  stages 130, 162, 172 and 186 did.

## Building in the container

Build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0`:
the container's disk is a fixed allowance and a full debug `target/`
filled it once.

- Two worktrees building at once each need their own `CARGO_TARGET_DIR`.
  Cargo keys workspace-crate artifacts by relative path and judges
  freshness by mtime, so a shared target hands one tree the other's
  build. When switching trees in one target, touch the sources
  (`git ls-files -z | xargs -0 touch`).
- Stale builds pile up under `target/debug/build/<pkg>/<hash>`: keep
  the newest hash directory per package and delete the rest when space
  runs low (a stage's merge with main can leave 10–25 GB behind).
  `target/release` and `target/wasm32-unknown-unknown/release` are
  caches that can go too.
