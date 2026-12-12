# The templates play on a phone and jump off the floor; the 2D one is seen from the side (stage 170b)

Closes two of 159's *Not yet* — a 3D game on a touch screen neither
walked forward nor turned, and neither template jumped — with what 170a
gave the input map (an `Area` button, a `TouchDrag` look, a finger owned
by the smallest zone it went down in). The 2D template stops being 0.4's
sprite moved in four directions: the user decided it becomes a side-view
character with a jump (the 0.5.1 spec, *Decided with the user*, 1).

- **The 2D template is a side-view character**, Godot's
  `CharacterBody2D` platformer script in our shape
  (`crates/xtask/template/lib.rs.tpl`, `main.ron.tpl`). The scene: a
  `Player` that is a `CharacterBody2D` (its defaults) with a box
  `Collider2D` of the sprite's size, standing at y −0.99 on a `Floor`
  whose box `Collider2D` has no body — 24 × 3.5 units, its top at −1.5
  and its bottom on the camera's lower edge (a `Camera2D` of size 5
  shows ±5), the character a skin (0.01) above it — beside 0.4's
  `Camera2D` and title.
  `fixed_update` sets the speed across from `move_left`/`move_right`
  (`Player::speed`, 3 units a second), adds `tick.gravity × delta` to the
  speed up and down, and moves it with `move_and_slide`, keeping the
  velocity the slide hands back (a fall stopped by the floor, a jump by
  a ceiling) on the `Player` for the next step — only from a move that
  happened, as the 3D template does, so a `Player` with no body does not
  fall faster for ever. `start` warns once of a `Player` with no
  `CharacterBody2D`. The map is still the engine's, copied: on a touch
  screen the bottom-left thumb walks and a finger in the bottom-right
  jumps, and W and Up jump as Space does. `move_up`/`move_down` are
  bound but no longer read.
- **A jump is asked for in `update` and done in `fixed_update`, only off
  the floor**, in both templates. A press is an edge of a frame, and a
  fixed tick runs as many times as the frame owes steps: none, at a
  frame rate above the step rate, so a press read there is lost on a
  120 Hz phone every other frame. `update` sets `Player::jump` (never
  saved, as `velocity`); the next step jumps if the last move ended on a
  floor (`CharacterBody2D::is_on_floor`, `CharacterBody3D::is_on_floor`)
  and clears it either way — a press in the air is forgotten, so there
  is no second jump, and no jump buffered for the landing. The jump sets
  the speed up to `Player::jump_speed`, after gravity: the first step
  rises at full speed, so a jump peaks at about v²/2g + v·Δt/2 —
  **4.5 m/s is 1.07 m** in 3D (the spec's "about 1 m") and **6 units a
  second 1.89 units** in 2D, under 9.81 at 60 Hz. On the field rather
  than the game: the game is a unit struct (`pub struct {{type}};`,
  checked by `both.rs`), and a press waiting for a step is the player's.
- **The 3D template on a phone** (`template/3d/default.input.ron.tpl`):
  each `look_*` gains `TouchDrag(zone: RightHalf, …, scale: 1.0)` after
  its stick, so the rig — which reads its look actions itself — turns by
  a finger dragged on the right half: at scale 1.0 a drag of the screen's
  height in a second is the stick pushed fully, 3 rad/s at the scene's
  `look_speed`; 10 px a frame on a 600 px side turns 0.05 rad a frame.
  On the rig's actions, not the `mouse_look_*` ones the game gates by a
  held cursor: a free cursor points at things, a finger dragged on the
  look half does not. `jump` is a button low in that half,
  `Touch(Area(left: 75, top: 55, width: 20, height: 35), Hold)` — 900..1140
  × 330..540 px on 1200 × 600 — instead of the whole bottom-right
  quarter, which could not have looked: the finger on the button is the
  button's (170a, the smallest zone), the rest of the half looks. Walking
  is the engine's bottom-left stick, which walks forward and back since
  170a. The `Player` gains `jump_speed` (4.5) and the jump above.
- **Arena's stick moves up and down**: `move_up`/`move_down` bind
  `Touch(BottomLeft, Up/Down)`, as the engine's map does since 170a; the
  arena is seen from above.
- **The 2D template's pin is re-digested on purpose**
  (`new_game/tests/two_d.rs`, now `the_2d_template_is_pinned_file_by_file`):
  `src/lib.rs`, `tests/plugin.rs` and `assets/scenes/main.ron` take new
  digests; `Cargo.toml`, `src/main.rs`, `tests/lobby.rs`, `build.ron` and
  `README.md` keep 0.4's, and the assets copied are the same. The
  reserved names follow the code, as 159 made them: a 2D game can no
  longer be called `CharacterBody2D` or `Entity`, and can be called
  `Transform2D`, which `src/lib.rs` no longer spells.

**What the engines do.** Godot's `CharacterBody2D` script template adds
`get_gravity() × delta` when not on the floor, sets `velocity.y` to a
jump velocity when `is_action_just_pressed` and `is_on_floor()`, sets
`velocity.x` from `get_axis`, then `move_and_slide()` — in
`_physics_process`, where Godot's input remembers which physics frame a
press was in, which ours does not (edges are a frame's; `Tick::input`).
It has no touch layout. Unity's Starter Assets third-person controller
keeps the press in a `jump` flag its input sets; `JumpAndGravity`, run
in `Update`, jumps from it while grounded and clears it whenever the
character is in the air — a press in the air is dropped, as here. Its
mobile canvas puts a virtual stick bottom-left, a look area on the
right and a jump button over it. Unreal's third-person template calls
`Jump()`, which sets a flag the character's tick consumes, and its
`DefaultVirtualJoysticks` touch interface puts a stick on the left and
a look on the right. Ours takes Godot's script for the motion, a flag
for the press as Unity's and Unreal's keep one, and the mobile layout of
Unity's and Unreal's.

Rejected:

- **`pressed()` read in `fixed_update`**: lost in a frame with no step,
  as above.
- **`is_held()` jumps**: a held button jumps again on every landing.
- **A jump along `CharacterBody2D::up`**: the template walks along x and
  falls by `tick.gravity`; Godot's script sets `velocity.y` too. A game
  with another up changes three lines.
- **Jump buffering and coyote time**: the platformer's
  (`games/platformer/src/jump.rs`); a template is the shortest game that
  plays.
- **The drag on `mouse_look_*`**: the game turns by those only while the
  cursor is held, which a phone never does.

**Pinned by**:

- The generated game's `tests/plugin.rs`, run in CI as `ci-game` and
  `ci-game-3d` and by `cargo xtask guide` (chapter 3), at 60 Hz with
  `App::new`'s gravity:
  - 2D (`template/plugin.rs.tpl`): **30 frames of `move_right` move 1.50
    units** (more than 1); **a jump rises 1.885** (more than 1, below 2 —
    a second jump would add as much again, and jump is pressed every
    tenth of a second while in the air) **and lands 0.0 from where it
    left** (within 0.01), rising 0.0 again once down (within 0.01 — a
    press kept for the landing would jump again); on a 1200 × 600 screen
    a thumb slid right a stick's radius in the bottom-left walks 1.50 in
    30 frames and a tap in the bottom-right rises 1.885, lands 0.0 and
    rises 0.0 again. **At 120 frames a second**, where every other frame
    runs no physics step, a one-frame press after an even and after an
    odd number of frames each rise 1.885 (more than 1, below 2): moving
    the press's read into `fixed_update` fails it (rose 0 for one of
    them, checked by that mutation).
  - 3D (`template/3d/plugin.rs.tpl`), on 1200 × 600: **10 frames of a
    10 px drag on the right half turn the camera 28.6°** (more than 10),
    to the right; **60 frames of the thumb slid up walk 4.00 m within
    0.00° of the camera's forward** (more than 2 m, within 2°); **a jump
    by Space and one by the button rise 1.070 m** (more than 0.8, below
    1.2 — no double jump, pressed every tenth of a second in the air)
    **and land −4.2 × 10⁻⁶ and −1.4 × 10⁻⁶ m from where they left**
    (within 1 cm), rising 0.0 m again once down (within 1 cm — measured
    from the lowest point since landing); a finger slid 30 px on the
    button turns the camera less than 0.01°.
  - Checked by mutating a generated game: a jump kept for the landing
    fails both jump tests of either template (3D: rose 1.070 m again), a
    jump allowed in the air fails them too (6.92 in 2D, 3.52 and 3.88 m
    in 3D).
- `crates/fanalor-core/tests/shipped_input_maps.rs`: every shipped map's
  stick and buttons on named zones read as 0.5.0's did (an `Area` and a
  drag were not 0.5.0's, and are skipped); the engine's, the 3D
  template's and arena's stick slid a radius up read `move_up` 1.0, down
  −1.0; on the 3D template's map a +100 px drag above the button reads a
  turn of 10.0 ± 1e-4 and no jump, a finger on the button presses jump
  and reads no look as it slides 100 px, and one beside it in the
  bottom-right looks (6.0 up for 60 px) and does not jump.
- `crates/xtask/src/new_game/tests/`: `three_d.rs` — the 3D map is the
  engine's but `jump` (without W and Up, its finger on the button), and
  each `look_*` the right stick and a drag on the right half at 1.0;
  `two_d.rs` — the new digests, one `CharacterBody2D` and two
  `Collider2D`s in the scene, by their `NAME`; `names.rs` — the 2D
  template reserves `CharacterBody2D` and `Entity`.

## Not yet

- **No drawing of the touch controls** in either template: the stick,
  the look half and the button are where a player's thumbs fall, not
  shown (the spec's non-goal, an engine on-screen control; the
  platformer draws its own hints).
- **The 2D template's camera does not follow**, and its floor ends 12
  units either side: walking off it falls.
- **No short hop** on an early release, no buffered jump, no coyote
  time.
- **Courtyard on a phone**: stage 171.
