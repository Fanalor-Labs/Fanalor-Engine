### Changed
- **Skinned meshes cost far less to draw on the CPU.** The draw list found
  every joint of every skin each frame by walking its path from the root,
  name by name, so a crowd whose characters wear several skinned pieces on
  one skeleton paid it once per piece. Each skin's joints are now kept
  from frame to frame and found again only when its `Skin3D` or the
  hierarchy changes — a joint renamed, reparented, despawned or spawned, a
  prefab swapped, a scene or a hot reload's world rebuilt. A hundred
  characters of six pieces on a 30-joint skeleton prepare their draw in
  about a quarter of the time (4.6 → 1.1 ms in the new
  `skinning3d/pose/100x6x30` benchmark). Nothing drawn changes (#250).
