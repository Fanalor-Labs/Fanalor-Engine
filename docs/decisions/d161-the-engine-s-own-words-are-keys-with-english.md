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
  "press J to jump" prompt uses the same. A key's English is winit's name
  for it (`KeyCode`'s and `MouseButton`'s `Debug`), so a winit update that
  renamed one would rename its key: `input/label.rs` pins the keys of the
  controls a game most likely binds, so such an update fails a test
  rather than a translation.
- **The joiners are keys too**: `options.joiner.or` (` / `, between a
  row's controls), `options.joiner.list` (`, `, between clashing actions),
  and the clash is a template of the whole row, `options.clash`
  (`{row}  (also {actions})`).
- **Buses and actions** are the game's names, so their keys are the
  game's too: `options.bus.<bus>` (else the bus's name as words,
  `Music`), `options.action.<action>` (else the title the game gave in
  `OptionsConfig::actions`, else the name as words). Looked up on every
  `update`, so a language switched while the screen is open shows at once.
- **The prefab's own words** — the title, the tab names, Reset controls,
  Back and the tooltips — are looked up the same way, by the shipped
  prefab's part names (`options.title`, `options.tab.display`,
  `options.back`, `options.tip.<row>`), with what the prefab says as the
  fallback: an untranslated game looks as authored, and a restyled copy
  keeps its own English where the table has none. Found quietly (a copy
  without a part has nothing to translate), written at open and whenever
  the language changes. A text or tooltip that names a `key` of its own
  is the locale's (`localize` writes it every frame) and left alone. The
  shipped prefab still names no `key`: a keyed text with no table shows
  its key (d113), and a game that is not translated must not show
  `options.title`.
- **A part missing from the prefab is said once a run**, not at every
  open: a game that left a label out on purpose is not told so at every
  visit to its menu. Still a warning — the first time is news.
- **The language is a row of the screen and a field of `Settings`.**
  `Language`, a dropdown in the Display page, lists the languages the
  game's tables are there for (`Locale::languages`: the `locale/*.ron`
  files, from the disk or the web build's pack, through the new
  `fanalor_assets::fs::files_in`, links followed) and the language the
  game starts in (`Locale::starting_language`) even with no table — a
  game written in English with only `es.ron` offers both — each named in
  its own words (`Locale::name_of`: the table's `"language.name"`, else
  the file's name, `es`). The names are read when the screen opens, not
  kept: the tables are small, a menu opens seldom, and a table saved
  since shows its new name the next time. A language the game switched
  to with no table is not offered. Switching back to the starting
  language with `set_language` is said as starting in it was (stage 162's
  rule), not as a failure. Chosen, it switches `tick.locale` at once and is kept in
  `Settings::language` (`Option<String>`, `None` and not written until the
  player chooses one — a file from before reads as one — so the language
  a game starts in or sets is not overwritten by one it never chose; the
  same rule as the HUD size, d159). `Settings::apply` (and so
  `apply_saved`, from `start`) switches to it — unless its table is gone,
  which is a warning and the game's language stays; the screen keeps the
  player's choice as it was until the player picks another, rather than
  recording the language the game fell back to. With fewer than two
  languages there is nothing to choose and the row is hidden. The row is
  optional and never warned about: a game's copy from 0.6.1 has none,
  and a game that does not want one deletes it. A part called `Language`
  that is not a dropdown is the game's own (a label it added before the
  row existed): left as it is, said at debug, and there is no row. A game
  that switches the language itself does so after
  `Settings::apply_saved`, or the player's kept choice puts its own back. Unity's "PlayerPrefs locale selector" keeps
  the player's choice the same way; Godot leaves it to each game.
  The settings file stays version 2: an older 0.6 build reading the new
  field ignores it.

Not yet: **the lobby screen's words** stay English — the same shape
fits it, a stage of its own. A part missing from the lobby prefab is
said once a run, as the options screen's is.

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
disk), `fanalor-core`'s `input/label.rs` (the keys of controls, the common
ones pinned; a table's name over the English), `prefab_parts.rs` (said
once), `options/settings/tests.rs` (a language kept and read back, none
not written, one with no table not applied), `options/screen/tests/
language.rs` — the shipped prefab opened in Spanish with a partial table
(the table's words, the English for the rest, a bus and a control the
table does not name); the language row listing English and Español,
switching to Spanish (the dropdowns written again), kept on Back and put
back at the next start; a game starting in English with only `es.ron`
offering `en` and Español and switching both ways; hidden with one
language; a copy without the row unwarned, and one with a `Language`
label of its own left alone — and `options/screen/tests/words.rs`: the
title, tabs, Back and every row's tooltip following the language and
back, a word the table lacks staying as authored, and a text with a key
of its own left to the locale.
