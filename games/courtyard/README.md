# Courtyard

A walled courtyard to walk around in the third person: push the crates,
open the hinged door to the garden, take the four gems, meet Mira by the
fountain and watch the TV play a 2D game by itself — Fanalor's 3D sample.
It is a game crate as `arena` is, alone for now; stage 161's server runs
its tick (`src/walk.rs`'s `walk` moves the player wherever it runs).

```sh
cargo run -p courtyard                                       # play it (click: mouse look, Esc: let the cursor go)
cargo test -p courtyard                                      # walk to a crate, open the door, take a gem; the first frame's picture
cargo test -p courtyard --test assets -- --ignored           # write the generated assets again
cargo test -p courtyard --test shots -- --ignored            # screenshots of a walk in target/demo-shots/
FANALOR_BLESS=1 cargo test -p courtyard --test screenshot    # draw the first-frame reference again
cargo build -p fanalor-editor -p courtyard                   # build the editor with it
cargo run -p fanalor-editor -- --game games/courtyard/build.ron scenes/main.ron
cargo xtask dist --web --manifest games/courtyard/build.ron  # for a browser
```

What shows what:

- **The player** is a `CharacterBody3D` moved by `move_and_slide`
  (`src/walk.rs`); its push force shoves the crates (`RigidBody3D`s) and
  swings the door, a hinge `Joint3D` with a limit and a rest spring. The
  camera is `CameraFollow3D`'s third person on a spring arm, turned by the
  mouse (`src/look.rs` grabs the cursor) or the right stick, and carries the
  `AudioListener`.
- **The character** plays idle, walk and run through a `Blend1D` tree on
  its speed (`animations/character.animator.ron`, `src/animate.rs`).
- **Gems** are sensors: a touch is a `CollisionEvent3D` (`src/gems.rs`).
- **Mira** is a `Sprite3D` billboard; her name tag is a `UiFollow` on the
  HUD.
- **The minimap** is a top-down orthographic `Camera3D` drawing into a
  render texture the HUD shows; **the TV** is a `Camera2D` drawing a 2D
  scene (`src/tv.rs`) into a render texture on a 3D plane.
- **Sounds**: a footstep each footfall of the walk or run the character
  plays, from the player's `Feet` (`src/footsteps.rs`), and the fountain's
  looping `AudioSource`.
- **The look**: a directional sun with shadows, an HDR panorama sky lighting
  the ambient, MSAA and pose interpolation (`default.render.ron`).

Every asset but the font is CC0 and made in this repository:
`tests/assets/` generates the level, the props, the sky, Mira, the
character, the sounds and the scene itself, and checks the shipped files
are what it writes, byte for byte (`assets/LICENSE.md`).
