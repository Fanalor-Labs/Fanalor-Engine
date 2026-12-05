# 0.5 progress — where to pick up

Working file, beside the spec (`specs/0.5-3d.md`). Delete it with the
spec once 0.5 lands.

## Done (reviewed, merged to `main`)

Stages 132–148 — built, cold-reviewed and fixed, merged with PR #168.
Each stage has its README roadmap row, its CHANGELOG notes under
Unreleased and its decision in `docs/decisions/`; the guide's 3D chapters
are `docs/guide/13-3d.md` and `14-models.md`.

Stage 149 (3D physics II: compounds, sleeping, events, the editor) —
reviewed and merged with PR #174.

Stage 150 (fixed-step pose interpolation, both dimensions) — reviewed and
merged with PR #175; its decision is
`docs/decisions/150-a-body-is-drawn-between-its-last-two-ticks.md`.

Stage 151 (mouse look: raw motion, cursor grab, pointer lock) — reviewed
and merged with PR #176; its decision is
`docs/decisions/151-mouse-look-is-a-rate-beside-the-stick-and-a.md`.

Stage 154 (3D animation: authoring and imported clips) — built beside
152, reviewed and merged ahead of it; its decision is
`docs/decisions/154-a-models-animations-are-clips-read-out-of.md`.

## Next: stage 152

3D physics III: queries, CCD, characters, the camera rig — the spec's
"### 152", with the notes 150's and 151's reviews left there (the rig
after the blend, `CharacterBody3D` in the interpolation and the owner
walk, look read per frame). On `feature/3d-152`. Then 153, 155 and the
rest of the spec in order.

Per stage, as "## Execution" says: implementer → cold reviewer → fixes
→ docs (the decision, CHANGELOG, the README and website roadmap row,
this file, the guide chapter the stage names).

## Building in the container

Build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0`:
the container's disk is a fixed allowance and a full debug `target/`
filled it once.
