### Fixed
- **A capsule character walking along a box floor's diagonal stays on it**:
  `move_and_slide` sometimes pushed a `CharacterBody3D` with a `Capsule`
  out through the bottom of a `Box` floor when its feet were over the line
  between two opposite corners of the box's top face — from a height of
  0.91 to -1.91 in one step on a floor 1 m thick. A shape cast now
  measures a capsule's overlap from its segment, and a skin-rounded box,
  cylinder or hull's from its inner shape, so an overlap of a hair is a
  distance parry measures exactly rather than a penetration it can get
  wrong (#245).
