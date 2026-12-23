# The engine's own words are keys with English behind them, and the language is an option

Issue #256, from Feudo, a game played in English and Spanish. A patch
(0.6.2): every change is additive (d173b).

The options screen (d122) wrote its own words — "Windowed", "VSync: on",
"Master 100%", "Jump: Space / Pad South", "press a key… (Esc cancels)"
— in English, again on every `update`, so a translated game's screen was
half English, and the game's only way out was to write its own words over
the engine's after every frame, matching the dropdown's choices by their
English text. A label the game took out of its copy of the prefab to stop
that was a warning every time the screen opened.

- **Each word the engine writes is a key of the engine's, with its English
  in the code** — `tick.locale.text_or("options.windowed", "Windowed")`
  (`Locale::text_or`, new). The game's table wins; a table that lacks the
  key — or no table at all — shows the English, not the key, and is no
  warning: a game need not translate the engine's every word, and one
  that does not is in English rather than wrong. A missing one is said
  once per key and language at `debug`, for a translator looking for what
  is left. `Locale::text` (a game's own keyed texts, d113) is unchanged: a
  key there is the game's, and a missing one is still a warning shown as
  its key. This is Unreal's `NSLOCTEXT(namespace, key, "source")` — a key
  for the table and the source string beside it in the code — rather than
  Godot's `tr("Windowed")`, where the English *is* the key: a key does not
  change when the English is reworded, so a translation is not lost to a
  typo fixed. Unity's Localization package ships no strings for its own
  UI either; its tables are the game's, as ours are.
- **Formatted words are templates with named places**, `{name}`:
  `"options.volume": "{bus} {percent}%"` — a translation moves the places
  where its language wants them (`"Volumen de {bus}: {percent} %"`).
  `fanalor_scene::locale::fill(template, &[("bus", "Música")])`, new and
  public so a game's code fills its own the same way. A place naming no
  value, or a lone brace, stays as written; a value is not filled again.
  Unreal's `FText::Format` named arguments, without plurals or genders —
  d113 rejected Fluent and said a string with places would come "until a
  stage needs more": the options screen is that stage, and it needs no
  more than this.
- **Names of controls** — `Space`, `Mouse Left`, `Pad South` — are
  `key.<the English name in snake_case>`: `key.space`, `key.mouse_left`,
  `key.pad_south`, `key.shift_left`, `key.pad_left_stick_x-`.
  `Binding::locale_key` answers it and `Binding::label(&locale)` looks it
  up; `Display` stays the English, for logs and files. A game's own
  "press J to jump" prompt uses the same.
- **Buses and actions** are the game's names, so their keys are the
  game's too: `options.bus.<bus>` (else the bus's name as words,
  `Music`), `options.action.<action>` (else the title the game gave in
  `OptionsConfig::actions`, else the name as words). Looked up on every
  `update`, so a language switched while the screen is open shows at once.
- **The prefab's own texts** — "Options", the tab names, "Back",
  tooltips — are the prefab's, as before: a game gives them a `key` in its
  copy. The shipped prefab names none, because a keyed text with no table
  shows its key (d113), and a game that is not translated must not show
  `options.title`.
- **A part missing from the prefab is said once a run**, not at every
  open: a game that left a label out on purpose is not told so at every
  visit to its menu. Still a warning — the first time is news.
- **The language is a row of the screen and a field of `Settings`.**
  `Language`, a dropdown in the Display page, lists the languages the
  game's tables are there for (`Locale::languages`: the `locale/*.ron`
  files, from the disk or the web build's pack, through the new
  `fanalor_assets::fs::files_in`), each named in its own words
  (`Locale::name_of`: the table's `"language.name"`, else the file's
  name, `es`). Chosen, it switches `tick.locale` at once and is kept in
  `Settings::language` (`Option<String>`, `None` and not written until the
  player chooses one — a file from before reads as one — so the language
  a game starts in or sets is not overwritten by one it never chose; the
  same rule as the HUD size, d159). `Settings::apply` (and so
  `apply_saved`, from `start`) switches to it — unless its table is gone,
  which is a warning and the game's language stays. With fewer than two
  languages there is nothing to choose: the row is hidden, and a prefab
  without one is no warning. Unity's "PlayerPrefs locale selector" keeps
  the player's choice the same way; Godot leaves it to each game.
  The settings file stays version 2: an older 0.6 build reading the new
  field ignores it.

Rejected: **English as the key** (Godot's `tr`) — a reworded English
string would orphan every translation of it. **Shipping Spanish (or any)
tables with the engine** — the engine ships none, and a game's tables are
its own; one table per game is what a translator is handed (d113).
**Translating `Display for Binding`** — `Display` has no locale to read,
and logs and files want one spelling.

Pinned by `fanalor-scene`'s `locale/fill.rs` (places by name in any
order; unknown places, lone braces and values left as written),
`locale/tests.rs` (`text_or` falling back unwarned; the languages listed
and named in their own words; no folder, no root),
`fanalor-assets`' `fs.rs` (the files in a folder from a pack and from the
disk), `fanalor-core`'s `input/label.rs` (the keys of controls; a table's
name over the English), `prefab_parts.rs` (said once), `options/
settings/tests.rs` (a language kept and read back, none not written, one
with no table not applied) and `options/screen/tests/language.rs`: the
shipped prefab opened in Spanish with a partial table — the table's words,
the English for the rest, a bus and a control the table does not name —
and the language row listing English and Español, switching to Spanish
(the dropdowns written again), kept on Back and put back at the next
start; hidden with one table or none.
