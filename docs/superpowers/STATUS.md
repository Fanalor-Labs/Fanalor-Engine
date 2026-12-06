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

Stage 152 (3D physics III: queries, CCD, characters, the camera rig) —
reviewed and merged with PR #178; its decision is
`docs/decisions/152-characters-and-rigs-in-3d.md`. The review notes 150
and 151 left in the spec's "### 152" are done (marked there).

Stage 154 (3D animation: authoring and imported clips) — built beside
152, reviewed and merged with PR #177, ahead of 152; its decision is
`docs/decisions/154-a-models-animations-are-clips-read-out-of.md`.

Stage 153 (3D physics IV: joints) — reviewed and merged with PR #179;
its decision is
`docs/decisions/153-3d-joints-are-2ds-solver-with-3d-angles.md`.

Stage 155 (skeletal skinning) — built beside 153, reviewed and merged
with PR #180; its decision is
`docs/decisions/155-a-skinned-mesh-is-bent-by-joint-entities-named.md`.

Stage 156 (3D networking: wire form and lag compensation) — built,
cold-reviewed and fixed on `feature/3d-156`; its decision is
`docs/decisions/156-a-3d-transform-travels-as-its-smallest-three.md`.

## Next: stage 157, then 158

2.5D — the spec's "### 157" — is being built on `feature/3d-157` (off
155). Then 158 and the rest of the spec in order.

Per stage, as "## Execution" says: implementer → cold reviewer → fixes
→ docs (the decision, CHANGELOG, the README and website roadmap row,
this file, the guide chapter the stage names).

## Building in the container

Build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0`:
the container's disk is a fixed allowance and a full debug `target/`
filled it once.
