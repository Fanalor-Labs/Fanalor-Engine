# A text field copies and pastes by the system's keys, on a clipboard a tick reads too

Issue #270, from a game whose first screen takes an invitation of some 130
characters nobody can type: `Typing::on_key` dropped whatever was pressed
with Ctrl, and a tick had no clipboard to read or write, so the game
brought `arboard` itself. A patch (0.6.3): every change is additive.

## The field

- **The keys are the platform's.** Ctrl+C, X and V on Windows and Linux,
  with Ctrl+Insert, Shift+Delete and Shift+Insert, which they still have;
  Cmd's on macOS, where Ctrl+V is a page down (`input/typing/shortcut.rs`).
  A letter is the one the layout types — Dvorak's V is on QWERTY's full
  stop — and, where the layout types no Latin letter (Cyrillic), the key a
  QWERTY has it on: egui's rule, and the browsers'. Ctrl+A, which went by
  the key alone, follows it now. Ctrl+Alt is AltGr on some layouts and is
  no shortcut, select all included: it types Polish ą.
- **A paste is typing.** It goes through `UiTextField::insert`: over the
  selection, within `max_chars` counting what the selection gives back,
  control characters left out, `changed` raised and `submitted` not. The
  game's own reads see the key as they see a typed letter's, and it asks
  `tick.ui.editing` before acting, as before.
- **A newline is left out, not turned into a space.** The component said
  so before it could paste, and Godot's `LineEdit` strips them
  (`strip_escapes`); browsers' and egui's one-line fields put a space. An
  invitation copied with its line's end, or wrapped in two by a mail
  program, is whole only without one. U+2028 and U+2029, which are no
  control characters and break a line all the same, go too.
- **A paste is cut at 32 768 characters** (`MAX_PASTE`) in a field with no
  `max_chars`, and says so: the whole text is shaped and laid out each
  frame it shows. That is what a Windows edit control takes by default.
- **Copying with nothing selected leaves the clipboard alone**, and so
  does a cut. Shift+Delete is then a Delete, as it was.
- **A cut whose copy is refused deletes nothing**, as far as a clipboard
  says so in time. Two do not. A browser's `writeText` settles later, so a
  refusal is a line in the log after the text is gone; off `https` there is
  nothing to ask, and nothing is deleted. Wayland's crate never says, and
  copies nothing while the window has no focus — which a key pressed in
  the field implies it has.
- **A frame reads the clipboard once**, however many pastes it holds, and
  types what it has itself copied without asking.
- **A field that shows a key is marked `UiSecretCopy`**, a component beside
  it, ticked in the field's inspector: what is copied or cut from it goes
  as `set_secret_text` puts it. A mark and not a field of `UiTextField`,
  whose fields are public and closed in a patch; and not the game's to do
  from a tick, which runs after the controls have copied. It masks
  nothing: the text still shows.
- **In the order they were pressed.** Ctrl+A then Ctrl+C in one slow frame
  copies what the first selected: each clipboard key remembers how much of
  the frame's typing came before it.

There is no password field in the engine; one will have to refuse copy and
cut, which are one function (`text_field/clipboard.rs`, `press`).

## The clipboard

- **`tick.clipboard`** (`fanalor_core::Clipboard`): `text()`,
  `set_text()`, `set_secret_text()`. A field of `Tick`, as `window` and
  `saves` are. Godot has `DisplayServer.clipboard_get`, Unity
  `GUIUtility.systemCopyBuffer`, both global; ours is lent to the tick, as
  everything a game touches is, which is what lets a test hand it another.
  `set_text` answers whether it was copied, for a button that says
  "Copied".
- **The system's only where there is a window.** An `App` starts with a
  text in memory, and `resumed`, which makes the window, puts the
  system's in its place. So `Headless`, every test, `fanalor-server` and the
  editor's in-process network clients never touch the system's, by
  construction rather than by each remembering. `Headless::clipboard_mut`
  is what a test copies and reads with. The editor's Play has the
  system's, as Unity's has.
- **A read has a second on Linux** (`clipboard/deadline.rs`). The program
  that copied answers a paste, and one that hangs froze the frame: three
  Ctrl+V on X11 took 72 s, `arboard` waiting 4 s for each of its six
  formats, and Wayland's crate waits for ever. The read is asked of a
  thread and given up on after a second, said once. While that read is
  stuck the next ones are `None` at once, so there is never a second
  thread, and what it brings at last is dropped: it is of an old paste.
  Three Ctrl+V now take one second. A copy still goes out on X11; on
  Wayland, one connection both ways, it is refused until the read ends.
- **The thread owns what it reads through.** `smithay-clipboard` borrows
  the window's `wl_display`, which must outlive it, and a stuck thread
  cannot be joined. So it holds winit's `OwnedDisplayHandle`, a counted
  reference to the connection, dropped after the clipboard: the display
  stays open as long as any thread uses it, however the loop ended, a
  panic through `run_app` included. Dropping an `App` joins the thread, or
  leaves it when it is stuck.
- **One connection, made when first used and kept** (`clipboard/
  system.rs`). On X11 and Wayland the program that copied answers every
  paste, so closing the connection would empty the clipboard. It is let
  go with the `App`: dropped, `arboard` hands X11's text to the
  desktop's clipboard manager.
- **`arboard`, and `smithay-clipboard` for a Wayland window**: what
  `egui-winit` has the editor use, already in the tree for native builds.
  `arboard` alone reaches only X11's there. Wayland's connection is made
  with the window, not lazily: it learns what is copied, and may copy,
  only through a seat it has seen take the focus
  (docs/api-notes/arboard-smithay-clipboard.md).
- **A failure is a `None`, or a `false`, said once** until something works
  again: no display, Windows' clipboard held by another program. Empty, or
  an image, is no failure and says nothing.
- **A secret** is marked for the system: on Windows out of the history and
  its cloud, which the system honours; on macOS and X11 with the mark
  history programs agreed on, which they may honour. Wayland's crate and
  the browser have none: it is copied anyway, and the log says so. Refusing
  would leave a player unable to copy their own key.

## The browser

A page may not read the clipboard by itself: `readText` asks for a
permission or shows a prompt, and answers later. The player's own Ctrl+V
needs neither — the browser fires `paste`, the text in it, in the same
gesture — but winit prevents every key's default, and with it that event.
So (`clipboard/page.rs`) a `keydown` listener that captures on the document
hears the key before winit's, and for a paste's alone switches winit's
`prevent_default` off; the loop's first look at the key, in the same call,
switches it back. The `paste` event's text waits for the loop, which types
it (`Typing::on_paste`), whether it came from the keys or from the
browser's menu. A paste into a text box of the page around the canvas is
that box's.

A copy is `navigator.clipboard.writeText` a frame after the key: within the
activation it gave the page. The page's own `copy` and `cut` events would
be sure of it and work off `https`, but have to be filled while the key is
being handled, before the frame that applies what was typed ahead of it:
the selection would have to be kept twice, and the C and X keys let through
too. `text()` is always `None`, said once.

All of it adds 6 203 bytes to 0.6.2's gzipped wasm: 6 855 486 with Rust
1.97, 8 021 under the budget. Rust 1.101, which CI has since moved to, makes
the same tree 6 803 653.

## The editor in Play

A key reaches the game while no text box of the editor has the keyboard,
as typing does (`app/game_input.rs`). egui turns the same Ctrl+C into a
`Copy` for the editor, which acts on its selection — Ctrl+D and Delete
too — only while editing, as its Edit menu does (`edit_keys.rs`, `heard`):
a field's text is not overwritten by entities, nor one deleted by a Delete
typed in it.

**Patch-safe.** `Edit`, `EditKey`, `TextInput` and `UiInput` are not
`#[non_exhaustive]`, so none could take a variant or a field. The keys go
beside them: `ClipboardKeys`, kept by `Typing` (private fields), and
`UiControls::update_with_clipboard` beside `update_with_panels`, which is
as it was. New in `fanalor-scene`: those, `ClipboardKey`
(`#[non_exhaustive]`), `ClipboardInput`, `UiClipboard`, `UiSecretCopy`,
`MAX_PASTE`. New in
`fanalor-core`: `Clipboard`, `Tick::clipboard` (`Tick` already had private
fields, so nobody outside builds one), `Headless::clipboard_mut`,
`Typing::clipboard` and `on_paste`.

Rejected:

- **Pushing a paste's text into `TextInput::typed`.** No new API at all,
  but a frame's typed text goes in before its keys, so Ctrl+A, Ctrl+V in
  one frame would paste and then select; and the clipboard would be read
  at every Ctrl+V, with no field to take it.
- **winit's `prevent_default` off while a field is typed in.** The page
  would then scroll on Space, search on `/` and move its own focus on Tab.
- **egui's clipboard, through `egui-winit`.** A shipped game has no egui
  layer; it has no mark for a secret, and it logs an error at every paste
  from an empty clipboard.
- **`arboard`'s `wayland-data-control`.** Marks a secret on Wayland, but
  brings a crate and works only on compositors with that protocol.

**Not yet**:

- The browser: a Paste button (`text()`), a copy on a page not served over
  `https`, and Safari and Firefox, which no test here runs.
- Nobody has run the Windows and macOS halves for this change; both are
  compiled. X11's was run by hand, and Wayland's in a headless sway, each
  with a program that hangs (`SIGSTOP`) as the clipboard's owner.
- On Windows and macOS a read has no deadline: `arboard` asks the system
  there, and a program that promised its text and hangs may hold it.
- **On Wayland the last keyboard going away may close the game**, with
  something copied: `smithay-clipboard` lets go of its data device, and an
  offer already on its way to it leaves libwayland's object ids one short
  (`not a valid new object id`), which ends the connection. Seen 4 times in
  some 700 keyboards taken away by a script. Any program with that crate,
  the editor too, has it; a game had no clipboard before. The fix is
  theirs. It is why there is one connection and not a second one to write
  with, which made it far likelier.
- Copying on the web shortly after a gesture only: a tick that copies on
  its own is refused by the browser, in the log.
- X11's primary selection (the middle button), and a context menu on the
  field.
- The key for Paste on a pad or a touch screen is the game's to draw.

**Pinned by**:

- `text_field/clipboard/tests.rs` (scene): the paste over a selection,
  `max_chars`, one line, the long paste, copy and cut, the refused cut,
  the order within a frame, a marked field's secret, one read a frame, and
  none without a field.
- `input/typing/shortcut.rs`, `input/typing.rs` (core): each platform's
  keys, the layout's letter, AltGr.
- `clipboard.rs`, `clipboard/system/tests.rs` (core): memory without a
  window; one lazy connection, its failures said once; a field's secret
  reaching the system as one.
- `clipboard/deadline/tests.rs` (core): a hung owner given up on, asked
  once, its late answer dropped; the thread joined, or left when stuck.
- `tests/clipboard.rs` (core): the keys and a tick, headless.
- `app/game_input/tests.rs` (core) and `edit_keys.rs` (editor): who has
  the keys in Play.
- `web/test/clipboard.mjs`: Chromium's own Ctrl+V, Ctrl+C, Ctrl+X and
  Shift+Insert, and that no other key reaches the browser.
