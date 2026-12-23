### Added
- **The options screen speaks the game's language.** Every word the
  screen writes itself — the display modes, the vsync, volume and HUD
  size labels, the binding rows, "press a key…", the names of keys and
  pad buttons — is looked up in the game's string tables by a key of the
  engine's (`options.windowed`, `options.volume`, `key.space`…), and is
  English where a table has no string for it, with no warning. Formatted
  ones are templates with named places a translation can move:
  `"options.volume": "Volumen de {bus}: {percent} %"`. The keys are listed
  in the guide's UI chapter (#256).
- **A Language row on the options screen**: with two string tables or
  more it lists the game's languages, each by its own name
  (`"language.name": "Español"`), switches the game at once and keeps the
  choice in `Settings::language`, which `Settings::apply_saved` puts back
  at the next start. Hidden with one table or none (#256).
- `Locale::text_or` (a string with an English fallback, unwarned),
  `Locale::languages`, `Locale::name_of`, `fanalor_scene::locale::fill`
  (`{name}` places filled in), `Binding::label` and `Binding::locale_key`
  (a control's name in the current language), and
  `fanalor_assets::fs::files_in` (the files in a folder, from the disk or
  a web build's pack) (#256).

### Changed
- A part missing from the options or lobby prefab is a warning once a run,
  not every time the screen opens (#256).
