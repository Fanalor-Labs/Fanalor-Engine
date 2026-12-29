### Fixed
- **A 3D mesh collider is solid in a world with no 3D body.** A
  `Collider3D` of `Mesh` had no shape until a 3D step built it, and a
  world with nothing to move takes no step: characters fell through a
  level's mesh floor and no ray or overlap found it, with nothing in the
  log. A character's move and every 3D query now meet it from the first
  tick, in a game, a `Headless` run and on a dedicated server, whether or
  not the world has, had or will have bodies; a mesh put in, scaled or
  saved again while playing is met as it is, and one that cannot be built
  is said once in the log. In a world with bodies too, a mesh is no longer
  missing for the first tick after it came (a game's request, decision
  d172).

### Added
- `PhysicsWorld3D::read_meshes` hands a 3D world of your own the meshes
  its queries build mesh colliders from; the engine's loop does it for a
  game. `Meshes::snapshot` answers a `MeshSnapshot`, every stored mesh by
  its path, sharing the triangles (decision d172).
