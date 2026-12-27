### Added
- **A game can measure a text: `tick.measure_text(&text, width)`.** It
  answers how large a `Text` is drawn in a `UiRect` that wide — its size
  in the rect's points and how many lines it takes — so a chat can stack
  lines of any length and a tag can be as wide as the name in it (#268).
  It is the layout the text is drawn with: wrapping, fallback fonts,
  inline tags, icons, line spacing and the current language's string, at
  any HUD size, and with no window too (`Headless`, a dedicated server).
  A box of the measured size always holds its text. The guide's UI page
  builds a chat with it (decision d168).

### Changed
- A game that lays out thousands of different strings no longer makes the
  text on the screen be shaped again each time the layout cache fills:
  what is drawn every frame stays in it.
