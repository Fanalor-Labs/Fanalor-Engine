# 0.5 progress — where to pick up

Working file, beside the spec (`specs/0.5-3d.md`). Delete it with the
spec once 0.5 lands.

## Done (reviewed, merged to `main`)

Stages 132–158 are built, cold-reviewed, fixed and merged. Each stage has
its README roadmap row, its CHANGELOG notes under Unreleased and its
decision in `docs/decisions/` (indexed in `docs/ARCHITECTURE.md`); the
guide's 3D chapters are `docs/guide/13-3d.md` and `14-models.md`, and
3D sound is in `06-audio.md`.

| Stages | What | PR |
| --- | --- | --- |
| 132–148 | names, `Transform3D`, the 3D pass and frame, materials, lights, shadows, sky, exposure, glTF, the 3D view, gizmos, 3D physics I | #168 |
| 149 | 3D physics II: compounds, sleeping, events | #174 |
| 150 | fixed-step pose interpolation, both dimensions | #175 |
| 151 | mouse look: raw motion, cursor grab, pointer lock | #176 |
| 154 | 3D animation: authoring and imported clips (built beside 152) | #177 |
| 152 | 3D physics III: queries, CCD, characters, the camera rig | #178 |
| 153 | 3D physics IV: joints | #179 |
| 155 | skeletal skinning (built beside 153) | #180 |
| 156 | 3D networking: wire form, lag compensation | #182 |
| 157 | 2.5D: `Sprite3D`, 2D on 3D surfaces, `UiFollow` | #183 |
| 158 | 3D audio: one listener per dimension, `spatial3d` | #184 |

PR #181 fixed CI on the way: the 3D physics gate and the benchmarks
now compare the PR against its base on the same runner, and the head is
really rebuilt after the base (decisions 148, "The gate", and d150).

## Next: stage 159, then 160–163

Nothing is in flight: no branch or agent holds unmerged work. Pick up
at the spec's "### 159" (`cargo xtask new-game --3d`), then 160–161
(`games/courtyard`), 162 (dogfood) and 163 (release 0.5.0), in order.

Per stage, as the spec's "## Execution" says: implementer → cold
reviewer → fixes → docs (the decision, CHANGELOG, the README and website
roadmap rows, this file, the guide chapter the stage names) → PR.

Notes from the 157 and 158 reviews that land in later stages (also
under "### 159" and "### 160" in the spec):

- **A listener in the 3D template and courtyard** (159, 160). With no
  `AudioListener` placed in 3D, every 3D source plays unpositioned (one
  warning). Put one on the `Camera3D` — or, the alternative to weigh in
  159, fall back to the active `Camera3D` when no 3D listener exists, as
  Godot does.
- **Positional one-shots** (160). Courtyard's footsteps need one:
  `TickAudio` one-shots are unpositioned, and a non-looping
  `play_on_spawn` `AudioSource` cannot be retriggered. Build a "play at
  an entity's place" call in 160, or record it as Not yet; a game can
  compute the gains itself meanwhile (`audio_listener::ears_3d`,
  `Ears3D::local`, `spatial3d`).
- **Sprite crowds** (160, 162). A `Sprite3D`'s atlas frame UV is part of
  its surface key, so sprites on different frames are separate draws;
  fine for courtyard's NPC, not for a crowd (UV per instance would be).
- **`UiFollow`'s camera** follows the screen shot covering the most of
  the screen; a minimap drawn into a render texture is not a screen shot,
  so courtyard's minimap does not steal name tags.

Open question for the user (not done): `codegen-units = 1` or LTO in
the workspace `[profile.release]`, raised when a CGU split moved a
benchmark by 51% in stage 155 (fixed in code, 5deb0fc).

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
