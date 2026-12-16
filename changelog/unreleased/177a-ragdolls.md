### Added
- **3D ragdolls** (stage 177a, `fanalor_scene::ragdoll3d`): a
  `Ragdoll3D` on a model's root describes the bodies it falls as — one
  `RagdollBone3D` per joint that gets one, naming the joint by path as
  the clips do, with a `ColliderShape3D` placed in the joint's space, a
  mass, and a `RagdollLink3D` to the bone above it (`Ball` with a cone
  and a twist, `Hinge` with a limit, or `Fixed`), measured from the
  bone's `rest`. Switched `active` while the game plays, each bone
  spawns a dynamic body at the hierarchy's root — moving as its joint was
  drawn moving, jointed to its parent bone's — and every frame after the
  physics steps and the pose blend each joint is written where its body
  is drawn. Switched off, or its owner despawned, the bodies go and the
  clips pose the joints again that frame. The bodies (`RagdollPart3D`)
  are left out of saves, the editor's play snapshot and undo, the
  hierarchy and replication; they never touch their owner's character
  or colliders, and a character's moves never meet them, so a predicted
  player walks through a ragdoll without a correction. While one is on,
  3D IK leaves its joints alone and its owner's clips fire no events. A
  ragdoll that cannot fall says why (`RagdollProblem3D`,
  `#[non_exhaustive]`) in the inspector and once in the log.
- **The editor** shows a `Ragdoll3D`'s switch, root, bone count and
  problem in the inspector; a ragdoll's bodies are not listed in the
  hierarchy.
- **The courtyard's character** has `HandL`/`HandR` tips at the end of
  its forearms.
- **Benchmark** `ragdoll3d/20-ragdolls`.
