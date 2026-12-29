### Added
- **A text field can hide what is written in it: `UiHiddenText`**, a mark
  beside a `UiTextField` for a password, "hidden text" in its inspector and
  `"UiHiddenText": ()` in a scene or prefab. It draws a `•` for each letter,
  or the `sign` it is given, with the caret, the selection, the pointer and
  the scrolling measured on them, and what an input method is composing is
  hidden too. The placeholder shows as it is; nothing is copied or cut, and
  a paste works. A sign the text's fonts lack is drawn as `•`, `*` or `-`,
  the first they have, never as an empty box (a game's request, decision
  d171).

### Changed
- `Debug` of `UiTextField`, `TextInput` and `Preedit` says how long the
  text is and not what it says: it may be a password (d171).
