### Added
- **Events on clips** (stage 175): `AnimationClip::events`, each a
  `ClipEvent` — a name at a time, a string argument, an optional
  `ClipSound` played at a `target` under the player, and a `min_weight` —
  fired once each time a player's clock passes it, at any frame rate
  (forward, across a loop's wrap, over several loops in one advance,
  backwards in reverse; never on a seek — nor on the move after one — a
  pause or a scrub). An event weighs its clip's crossfade weight at its
  own moment, times its share of a blend tree, times its layer's weight;
  in a blend tree only the heaviest clip *with events* fires, at its own
  share, so a slow walk mixed mostly with an idle still steps. One
  advance crosses at most 1000 events' worth of whole loops. Games read
  them in the next frame's `Tick::clip_events` (`Headless::clip_events`
  in tests); sounds play by themselves. `keyframes::advance_firing` is
  `advance` with the events handed out.
- **A model's clips' events** in its import settings:
  `ModelImport::events`, by animation name; `ModelClips::setting_name`
  answers the name a clip's settings are kept under.
- **The Timeline's events lane**: add at the playhead, drag, name and
  argument in a popup, delete by a right click, undone a gesture at a
  time; for a model's clip, written to its import settings, and its Undo
  and Redo write them again. The inspector's import settings Save keeps
  the events on disk.
- **Benchmarks** `keyframes/events-4` and `keyframes/events-0`: 1000
  players, four footfall events a clip or none.

### Changed
- **The courtyard's footsteps come from its clips' events**: `Walk` and
  `Run` carry a footfall sound at each foot's mid-stance — one phase in
  both gaits, so a walk/run blend steps evenly — in
  `character.gltf.import.ron`, played at the shin. `Player::grounded`
  (replicated) makes the animation stand off the floor, so a fall makes
  no steps. The stride arithmetic
  (`footsteps.rs`), the `Footsteps` component and the player's `Feet`
  entity are gone.
- **Breaking, `fanalor-scene`:** `AnimationClip` has a new public field,
  `events`: a struct literal adds `events: Vec::new()` or ends with
  `..AnimationClip::default()`. Clip files without it read as before.
- **Breaking, `fanalor-assets`:** `ModelImport` has a new public field,
  `events`: a struct literal adds `events: BTreeMap::new()` or ends with
  `..ModelImport::default()`. Import settings without it read as before.
