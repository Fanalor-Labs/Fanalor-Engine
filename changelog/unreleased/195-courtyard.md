### Added
- **The courtyard sample shows what 0.7 draws**: a ground of flagstones, moss
  and worn earth, a torch that flickers and casts shadows with its flame and
  smoke, footprints that fade, dust at a run and at a landing, a ring where a
  tag would land, and ambient occlusion. Each is a small file to copy from,
  named in chapter 13 of the guide.
- The courtyard has the options screen, by a button of its HUD, Escape or a
  gamepad's Start: the graphics' quality, the volumes and the keys.

### Changed
- In the courtyard, Escape with the cursor free opens the options; with the
  cursor held it lets it go, as before.
- **Where more `Decal3D`s are in view or on a mesh than are drawn, the higher
  `order` is kept first**, and the nearest among equals: a crowd of footprints
  no longer pushes the ring of an aim off the floor. Before, only the distance
  decided.

### Fixed
- **An open dropdown follows the keys and the gamepad while the mouse lies
  still over its list.** The highlight went back under the cursor every frame,
  so nothing else could be chosen. It follows the mouse again once it moves.
- In the courtyard and the platformer, a reload of the game's code in the
  editor no longer leaves an open menu whose buttons do nothing.
- The guide's example of a model's import settings had its `materials` as
  plain text, which the file does not read as: it is
  `"Wood": Path("materials/oak.material.ron")`.
- A packed game, in a browser or on a phone, no longer warns on every load
  about each model that has no import settings.
