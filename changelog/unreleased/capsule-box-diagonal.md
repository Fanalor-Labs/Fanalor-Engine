### Fixed
- **A character walking along a box- or hull-shaped floor's diagonal stays
  on it**: `move_and_slide` sometimes pushed a `CharacterBody3D` out through
  the bottom of a `Box` or `ConvexHull` floor when its feet were over the
  line between two opposite corners of the floor's top face — from a
  height of 0.91 to -1.91 in one step on a floor 1 m thick. It happened to
  `Capsule` characters, and to `ConvexHull` ones with no `skin`. A shape
  cast now measures a capsule's overlap from its segment, and a
  skin-rounded box, cylinder or hull's from its inner shape, so an overlap
  of a hair is a distance parry measures exactly; and any overlap left to
  parry's penetration query is measured both ways round, keeping the
  shallower, so a wrong answer from one side is not acted on (#245).
