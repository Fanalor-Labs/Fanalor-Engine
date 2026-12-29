# A field hides its text by a mark beside it, and shows a sign for each letter

From a game whose first screen asks for a password: `UiTextField` always
showed its text, and the game gave the field a font in which every letter
is a dot, which hid its placeholder too and let through any letter the font
lacked. A patch (0.6.4): every change is additive.

## The mark

- **`UiHiddenText`, a component beside the field**, written in a scene as
  `"UiHiddenText": ()` and ticked in the field's inspector. Not a field of
  `UiTextField`, where Godot's `LineEdit.secret` and Unity's
  `InputField.contentType` have it: ours is all public fields and not
  `#[non_exhaustive]`, so a patch cannot give it one without breaking every
  game that builds it whole. The mark is `#[non_exhaustive]`, so what it
  says can grow.
- **It is not `UiSecretCopy`, and wins over it.** That one is for a text
  that is there to be read and copied, a key; this one for a text that is
  not to be read, so nothing is copied or cut, asked as a secret or not. A
  field may have both: a button that shows the password takes
  `UiHiddenText` off while it is held, and `UiSecretCopy` then keeps a copy
  out of the clipboard's history. The keys read one value made of the two
  (`text_field/privacy.rs`).
- **`sign`, `•` unless the mark says another**, as Godot's
  `secret_character` and Unity's `asteriskChar`; left out of the file when
  it is the usual one.
- **A sign the fonts lack is not an empty box.** The first of the mark's
  own, `•`, `*` and `-` that the text's font chain has a glyph for — the
  chain the shaper falls back along (the text's font, the language's, the
  default) — and a space when they have none of them. The letters are never
  the fallback. A control character or a line separator is no sign.

## What is measured on the signs

One sign for each `char`, which is what the field's caret, `max_chars` and
selection count (d112). A letter with a combining accent, or an emoji of
several, is so several signs, as it is several presses of an arrow.

The text is replaced where it is about to be shaped, not where it is drawn:
`Text::content` holds the signs, and so do the caret's stops, the
composition's underline, the scroll, the pointer's hit and the arrows'
order. So the letters reach neither the layout cache nor the glyph atlas,
and right to left letters are laid out as the signs are, left to right. The
test draws narrow, wide, spaced, Hebrew and mixed texts of one length and
asks for the same vertices. The placeholder is shown as it is.

## Where else it would show

- **Words.** Ctrl and an arrow stop at a space, and so would tell where one
  is. A hidden text is one word: they go to its ends, and Ctrl+Backspace
  deletes to the start, as in browsers. There is no double click yet.
- **The input method.** What it is composing is drawn as signs too. Its own
  candidate window is the system's: on Windows the input method is kept out
  of a hidden field, as the system's password boxes keep it; Wayland is
  told the purpose is a password (`ImePurpose::Password`), which on-screen
  keyboards and input methods heed. macOS keeps it on, for winit combines a
  dead key and its letter only through it and a password with an accent
  could not be typed. X11 has no way to say it (`app/ime.rs`).
- **Logs.** `Debug` of `UiTextField`, `TextInput` and `Preedit` say how
  many bytes there are, for every field: the mark is another component,
  which `Debug` does not see. `ClipboardKey`, `Typing` and `Clipboard`
  already did so (d166). Nothing in the engine logs a field.
- **The editor.** The inspector's box for the text is a password's while
  the mark is on, which egui neither copies nor cuts; in Play it would
  show what was typed.
- **The network.** No field is replicated unless a game registers it so.
- **The browser.** Text is typed on the canvas, with no DOM element: there
  is no `type=password` to set, no autofill, and nothing for the page to
  keep.
- **What is not hidden**: the component's `text`, which the game reads to
  sign in. A scene file saves it, as it saves any text an author writes
  there, and the MCP's `scene_read` shows it. Play's world is not saved in
  the scene, and save games hold what the game puts in them.

## Not wiped from memory

The request's idea was to `zeroize` the text when it changes and when the
field goes. It would wipe one copy of many. A letter typed is winit's event
string, then the frame's `TextInput`, cloned for the controls; a paste is
the system's, `arboard`'s and ours; a `String` that grows leaves its old
buffer behind, at each of the first letters; and the game clones the text
to hash it or send it. Whoever can read the process's memory finds one of
those, or reads the keys. An honest version has every one of them in a type
that wipes itself, `UiTextField::text` included, which is a break of the
API — and wasm's memory and a swap file are still out of its reach. A
`Drop` for `UiTextField` alone would break games too: `..default()` cannot
build a type that has one, nor `text` be moved out of it. So the engine
wipes nothing and says so; a game that wants less of it in memory can
empty the field once it has signed in.

**Patch-safe.** New in `fanalor-scene`: `UiHiddenText` (`NAME`, `sign`,
`with_sign`), registered by default. `Debug` is written by hand where it was
derived, the trait there still. An engine before it reads the scene, keeps
the unknown component and shows the text.

Rejected:

- **`UiSecretCopy` hiding the text too.** It shipped saying the text shows
  all the same; an invitation or a key marked with it would vanish.
- **A run of boxes or circles drawn as quads.** No font needed, but it is a
  second way to measure a line beside the shaper's, and the sign would not
  have the text's size and weight.
- **The last letter shown for a moment**, as phones do. It is for typing
  without a keyboard's feel, and shows what this hides.

**Not yet**:

- macOS's secure event input, which keeps other programs from reading the
  keys, and X11's candidate window.
- A screen reader's role for it: the engine's UI has no accessibility tree.
- An on-screen keyboard on a phone's browser, for any field (stage 171);
  it will need a DOM element, and this one a `type=password`.
- A warning for Caps Lock, and a button that shows the text: the game's to
  make, by taking the mark off.
- Nobody has run the Windows, macOS and Wayland halves of the input method,
  nor the restart of one left composing as another field takes the focus
  (`Ime::starts_over`, so that the next field does not show it).

**Pinned by**: `ui/mesh/tests/hidden_text.rs` (the same picture whatever
the letters, the caret, the placeholder, the pointer, the arrows),
`ui/text_field/hidden_text/tests.rs` (the sign and its fallbacks in real
fonts, the scene file, copy, cut and paste, the composition, words, the
mark taken off), `ui/text_field/tests.rs` (`Debug`),
`crates/fanalor-core/src/app/ime.rs`, and
`crates/fanalor-core/tests/clipboard.rs` (the keys, headless).
