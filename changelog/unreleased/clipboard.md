### Added
- **A text field copies, cuts and pastes.** Ctrl+C, Ctrl+X and Ctrl+V (Cmd
  on macOS), and Ctrl+Insert, Shift+Delete and Shift+Insert but on macOS,
  work in any focused `UiTextField`, with no code of the game's; in the
  browser too, tested in Chromium alone and not in Safari or Firefox. A
  paste is typed over the selection, on one line and within `max_chars`
  (32 768 characters where there is none), and the field reads as changed;
  the keys are found by the letter the player's layout gives them (#270,
  decision d166).
- **A game has the clipboard: `tick.clipboard`.** `text()` reads it and
  `set_text` copies, for a button that pastes or copies an invitation;
  `set_secret_text` copies a password or a key and asks Windows (its cloud
  too), macOS and X11 to keep it out of the clipboard's history. A page
  may not read the clipboard, so in a browser `text()` is `None`. A
  `Headless` run and a dedicated server have one of their own, in memory,
  that `Headless::clipboard_mut` reaches: a test never touches the
  system's (#270).
- **`UiSecretCopy`**, a mark beside a `UiTextField` that shows a key or a
  password: what the player copies or cuts from it is copied as
  `set_secret_text` does. It does not mask the text (#270).
- On Linux a paste waits a second at most for the program that copied, so
  one that hangs does not hold the game (#270).

### Fixed
- Ctrl+A in a text field is the key the layout types an A with: on an
  AZERTY keyboard it was Ctrl+Q's. AltGr+A, where it comes as Ctrl+Alt, no
  longer selects everything (#270).
- The editor's Ctrl+C, X, V, D and Delete act on the selected entities only
  while editing, as its Edit menu's items do. In Play they were heard too:
  a key meant for the game's text field copied or deleted an entity (#270).
