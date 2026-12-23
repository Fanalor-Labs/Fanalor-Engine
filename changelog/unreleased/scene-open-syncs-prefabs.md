### Fixed
- **A game's opening scene arrives with its prefab instances whole.** The
  scene a game with its own binary opens with (`App::load_scene`, before
  its first frame) was spawned but its prefab instances were never brought
  in step with their prefabs, as every other way of opening a scene does:
  an instance saved as its root alone was a root with nothing under it,
  and a part added to a prefab after the scene was saved was missing, with
  nothing logged. It is now synced as a tick's scene change is (#253).
  Not yet on a networked client for a replicated instance it sets aside
  for the server's copy: that one is restored as the level saved it
  (decision d137).
