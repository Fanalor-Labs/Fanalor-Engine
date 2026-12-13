# A fast body is stopped ahead of the solve, and swept after it

Stage 75b. A step collides once, at the poses it starts from, then moves
every body by its solved velocity, so a body crossing more than its own
size in a step can begin on one side of a wall and end on the other with no
contact ever found. `continuous` (physics) closes that, on by default
(`SolverParams::continuous`), with Box2D v3's split: a **fast** body — one
moving more than half its thinnest extent in a step (`b2ComputeShapeExtent`,
Box2D's safety factor) — is swept against **static** geometry, and a
`RigidBody::bullet` (`#[serde(default)]`) against kinematic and dynamic
bodies too, never against another bullet.

- **Two passes, as Box2D's speculative contacts and its time of impact.**
  Before the solve, each awake fast body's predicted move (velocity plus a
  step of gravity) is swept, and what it would meet is handed to the solver
  as a *speculative* contact: the pair's manifold measured as though both
  shapes were grown by half the gap (`narrow::speculative`, the hull code
  with the radii raised and the separations given back), so it has the
  right features and positive separations. The solver already let a
  positive separation close exactly and no further — a rigid stop, in the
  step it happens, with restitution and friction as any contact has. After
  the solve, each fast body's actual move is swept again, and one that
  still meets something — knocked off its predicted path, or turning — is
  moved back to the time of impact a hair short of it, velocity kept; the
  next step's speculative contact stops it.
- **Why not stop at the time of impact and leave the next step's overlap to
  it.** Tried first: an overlap is a soft contact, and at 300 units a second
  the soft push lets the body sink half a tenth-thick floor in a sub-step —
  past the middle, the floor's far face is nearer and the body goes through.
  The speculative contact is rigid; an overlap never forms.
- **The time of impact is conservative advancement with the turn bounded**
  (`continuous/toi.rs`, Mirtich's method, which Box2D's started from):
  advance by the gap over the move's length plus its turn times the shape's
  reach, so no point of the shape covers the gap in that time and the walk
  cannot pass through. A shape overlapping at the start is left to the
  contacts; one within reach is met only if it is moving in. A bullet's
  sweep against a moving body uses the move relative to it before the solve,
  and its end pose after.
- **Filters as contacts have them**: collision layers, sensors (never
  targets), the pairs a joint keeps apart, and one-way colliders — met only
  from the solid side and never while letting the pair through.
- **Speculative contacts are solved, not reported**: a contact about to
  happen is not one yet, so they reach neither `contacts()` nor events.
  **Amended (0.5.2):** what *touches*, for events, is no longer only an
  overlap. A solid pair touches while it overlaps or is apart by no more
  than `SolverParams::touching_distance` (0.02, in `Overlaps::near`) —
  Box2D v3's rule: a contact is touching while its manifold has a point
  (`pointCount > 0`), and its manifold keeps points within
  `speculativeDistance` (four linear slops, 2 cm), so a pair a hair apart
  is touching. A fast body this decision stops exactly at a face, then
  bounces (restitution) or lands (none), starts the next step within the
  distance and so touches then: a `Began` that step, an `Ended` once it
  has moved off past the distance. Before, it began the next step apart
  or at a rounding error's overlap and its hit was a coin toss —
  breakout's ball bounced off bricks it did not break (275 of the bounces
  its `tests/bricks.rs` shoots on 0.5.1), while a landing that stopped at
  `+0.001` reported nothing until gravity pushed it in. Near pairs are
  touching but not solved: 2D still solves overlaps and these speculative
  contacts only (`contacts()` is what the solver resolved, unchanged), and
  sensors still touch only while they overlap. The broad phase grows its
  bounds by the distance so the near pairs are candidates. 3D always had
  the rule (its pairs are given contacts within `speculative_distance`),
  and its `continuous.rs` pins the fast bounce there too.
  A first fix reported a pair the solve closed for that one step only; a
  fast landing under gravity then began, ended a step later at a gap of
  ~0 and began again (72 of 120 drops) — what a touching distance does
  not do.
- **The cost** is a length against an extent for every awake body, and the
  sweeps for the fast few. `examples/stress.rs` runs every scene with it on
  and off: the level and the pyramid are the same within this machine's
  noise, and a hundred balls fired at a thin wall, every one fast, cost
  about 0.05 ms a step. The touching distance (0.5.2) costs the pairs it
  adds: the broad phase's grown bounds find more, and each apart one is
  measured. First built on `speculative` (two hulls, general SAT) with no
  cache, it cost a 210-box pile 11–13% a settling step, the pile asleep
  25–29% and 1000 circles 1 mm apart 4.4× (0 pairs against ~3900).
  `narrow::proximity` now answers overlap, near or apart in one pass —
  box/box inside the box–box test's own face axes, circle/circle and
  box/circle in closed form, `speculative` only for the rest — and
  `sleep/near.rs` keeps a sleeping near pair as resting contacts are
  kept, checking the static or kinematic side's shape since a near pair
  wakes nothing. Same binary, distance 0 against 0.02 (release, this
  machine): the settling pile 284 against 298 µs a step (+5%; +4.3% in
  instructions), asleep 99–103 against 107 µs (+4–8%), the circles
  158 against 441 µs (2.8×, all of them near pairs). `Touching` diffing
  a sorted list instead of rebuilding a `BTreeMap` made every touching
  pair cheaper too, so against 0.5.1 (`cargo xtask bench --compare`)
  `physics/pile/settle-210` is 339 → 297 µs and `physics/step/1k-bodies`
  546 → 539. Positions are bit-identical with the distance at 0 or 0.02
  (a 210-box pyramid, 900 steps, sleeping on and off): near pairs are
  never solved.

Rejected: **solving a speculative margin on every contact** — Box2D v3's
first line of defence, but here the solver resolves overlaps only, and
the solved contacts (`contacts()`), sleeping and one-way passes rest on
that; the speculative contact is confined to the fast bodies that need it
(touching within the margin, for events, is the 0.5.2 amendment above —
no solve); **bullets
by default** — every fast body against every moving one is the n² the split
exists to avoid; **sub-stepping the whole world at the time of impact** —
Box2D v2's, and the reason v3 dropped it: one fast body re-solves
everything; **a step-length cap on velocity** — hides the bug rather than
solving it.

The amendment is pinned by `tests/touching.rs`'s
`a_fast_bounce_off_a_face_it_never_overlaps_still_began` (0.2 bouncy
circles at 7–10 units a second into a box from 40 offsets each: one
`Began` and one `Ended` every time; 40 of 120 silent before) and
`a_fast_landing_that_does_not_bounce_begins_once_and_never_ends` (a
0.2-wide circle and box dropped at 8, 15 and 30 units a second from 20
heights each: one `Began` and nothing else over two seconds), by the
rest of that file (a hair apart touches, further does not, a sensor or a
one-way platform from below does not, a distance of 0 is overlap only, a
floor slid from under a sleeping body a hair above it ends the pair), by
`narrow/proximity.rs`'s tests (its answers against `manifold` and
`speculative`), and breakout's `tests/bricks.rs`.

Pinned by `continuous/toi.rs` (a box at a thin wall where its face reaches
it, a spinning bar stopped just short by its end, away and short of it
nothing, an overlap left alone) and `tests/continuous.rs`: a box, a circle,
a capsule and a polygon at 200 units a second never past a wall a tenth
thick; with it off the circle tunnels; a fast bouncing ball comes back; a
300-unit fall lands on a thin floor; a bar spinning at 60 rad/s neither
passes nor sinks into a wall; a bullet stopped by a thin dynamic plank
(pushing it) and a plain body passing it; a one-way platform catching a
fast fall and letting a fast rise through; a wall on a layer the body does
not see passed.
