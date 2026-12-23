### Fixed
- **A game's opening scene arrives with its prefab instances whole.** The
  scene a game with its own binary opens with (`App::load_scene`, before
  its first frame) was spawned but its prefab instances were never brought
  in step with their prefabs, as every other way of opening a scene does:
  an instance saved as its root alone was a root with nothing under it,
  and a part added to a prefab after the scene was saved was missing, with
  nothing logged. It is now synced as a tick's scene change is (#253).
- **A networked client's replicated prefab instances arrive whole.** A
  client sets a level's replicated entities aside and spawns each from
  the level's own records when the server sends it; a prefab instance
  among them was never brought in step with its prefab, so one saved as
  its root alone had nothing under it on the client, and a part added to
  the prefab since was missing there. It is now synced once the server's
  spawn brings it back — that instance alone, not other copies of the
  prefab the game has changed — its new parts under the same ids as on
  the server. A replicated part among them is the server's entity, with
  its name, sprite and place under the instance, not a second copy
  (#253).
