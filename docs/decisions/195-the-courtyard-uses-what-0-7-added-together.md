# The courtyard uses what 0.7 added, together (stage 195)

0.5's sample had a plain floor, no lamp, no particle, no decal and no way to
pick a quality. It now has one of each, made as a game makes them: files the
editor writes and calls a game's `Tick` has. Each is a file of its own in
`games/courtyard/src`, and what follows is why each is the shape it is.

- **Effects are made by each screen, from what it already has.** Every end
  plays every player's clips from the velocity replication brings, so each has
  the footfall events (stage 175) a footprint and a puff of dust need, a round
  trip late for the others as their feet are. Nothing was added to a snapshot,
  to `Player` or to the protocol. A dedicated server makes none.
  Sending each step, as a shot's hole would be sent, was the other way: it
  buys prints that are the same on every screen, which nobody compares.
- **A step asks for the ground under its foot** (`steps.rs`), the ray the
  feet's IK already casts (`feet/ground.rs`), rather than taking the player's
  own height: on the tower's flights a print lies along the slope. None is
  left on a body that is not static — a crate, dynamic where the match is
  decided and kinematic on a joined client — which would be moved from under
  it: the print would stay in the air.
- **The players take no decal.** A footprint's box reaches the boot that
  leaves it. The character's meshes are on a light layer of their own, which
  changes no light, and the decals name the scenery's.
- **The floor is drawn in squares of 6 m and collided whole.** A mesh takes
  16 decals, those nearest the eye, so a floor in one piece would hold 16
  prints. The squares are primitives of one glTF mesh, so they are still one
  node and one material; the collision meshes are `-colonly` boxes, so a
  capsule meets no seam between squares.
- **The ring has a higher `order` than the prints**, which is also what is
  kept where a square of the floor has more than its 16 (decision 191).
- **60 decals at once** (`decal_limit`), not the engine's 256: a view lays 64,
  and past them the farthest go, which would be seen going. 60 and the ring
  are all drawn.
- **The torch has no code.** Its flicker is a looping clip on
  `Light3DEnergy`. The light stands still, so its six shadow tiles are drawn
  again only when something near it moves; a flicker that moved the lamp too
  would draw them every frame.
- **The ring is the tag's own ray**, cast by the same reach, mask and aim
  (`aim.rs`), not a cursor of its own: what it goes round is what a tag would
  stun on that screen. The server still decides.
- **The options open over a game that goes on.** A match cannot pause for one
  player, and alone the yard has nothing to lose by going on. `Pilot::Still`
  steers this screen's player meanwhile, so the input a client sends is
  nobody's, rather than each action being asked whether a menu is open. The
  camera's rig has its look actions taken from it until the screen closes, for
  the stick and the finger it reads by itself.
- **Escape is two things, a step each.** With the cursor held it lets go, as
  it did; with it free it opens the options. A pad's Start opens them either
  way. The Escape that closes the lobby's screen is not also the one that
  opens the options.
- **The torch hangs on the east wall**, which the sun leaves in shade: its
  light shows by day, and it is in the yard's first view.

What the stage found in the engine and mended: an open dropdown's highlight
went back under a mouse lying still each frame, so neither keys nor a pad
could choose; the guide's example of a model's `materials` did not parse; and
a packed game warned about every model without import settings. What it left
as it is: `soft` particles need the depth ambient occlusion draws first, which
medium and low leave out, so there the smoke and the dust meet the ground with
an edge.
