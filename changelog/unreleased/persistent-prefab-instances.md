### Fixed
- **A scene change no longer resets the prefab instances that stay.** Every
  scene loaded, changed to, loaded beside, unloaded or streamed put every
  prefab instance in the world back to its file, undoing what the game had
  changed on it: a `Persistent` HUD lost its texts and showed its hidden
  panels again at each change of level. Only the instances the new scene
  brings are brought in step with their files now (a game's request,
  decision d086). A prefab saved while the game plays still reaches all its
  instances.
- **A `Persistent` entity keeps its children when what brought it goes.**
  A streamed region that unloaded, or a scene change replaced half way,
  left the entity and took what the file hung under it. A prefab instance
  so kept from a load that was cut short is whole too (decisions d086,
  d151).
- **A replication client's level brings its replicated prefab instances in
  step with their prefabs.** One saved as its root alone, or before its
  prefab gained a part, arrived without it until the next scene request
  (decision d137).

### Added
- `prefab::sync_among` syncs the prefab instances among the entities it is
  given, where `sync_all` goes over the whole world's.
