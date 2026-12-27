### Changed
- **A 3D character's move and a 3D query cost what is near them, not what
  the world holds.** `move_and_slide`, `refresh_contact`,
  `query3d::{ray, ray_from_outside, shape_cast, overlap, mass}`, a camera's
  spring arm and the rewound queries looked at every `Collider3D` of the
  world; they now find the few they may meet in a tree of bounds. A move
  among 800 far boxes goes from 49 µs to 1.7, and 110 moves in a world of
  600 colliders from 8.3 ms to 0.34. The answers are the same, to the bit and
  in the same order, and still of the colliders where they are at that
  moment: one spawned, moved, hung elsewhere, resized or despawned since
  the last step is seen as before. Putting far things on layers of their
  own to keep moves cheap is no longer needed. A pass over
  `world.query_mut::<Transform3D>()` makes the next query look at every
  collider again: `get_mut` the ones that move (#271, decision d165).

### Added
- `SparseSet::changes` with a `ChangeCursor`: which entities' components
  were inserted, removed or lent mutably since a reader last asked, for
  code that keeps something in step with a storage. A storage nobody asks
  keeps no log. `SparseSet::position` answers where an entity comes in the
  storage's order (#271).
