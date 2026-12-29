### Fixed
- **A scene change no longer resets the prefab instances that stay.** Every
  scene loaded, changed to, loaded beside, unloaded or streamed put every
  prefab instance in the world back to its file, undoing what the game had
  changed on it: a `Persistent` HUD lost its texts and showed its hidden
  panels again at each change of level. Only the instances the new scene
  brings are brought in step with their files now (a game's request,
  decision d086). A prefab saved while the game plays still reaches all its
  instances.

### Added
- `prefab::sync_among` syncs the prefab instances among the entities it is
  given, where `sync_all` goes over the whole world's.
