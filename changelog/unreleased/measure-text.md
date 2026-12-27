### Added
- **A game can measure a text: `tick.measure_text(&text, width)`.** It
  answers how large a `Text` is drawn in a `UiRect` that wide — its size
  in the rect's points and how many lines it takes — so a chat can stack
  lines of any length and a tag can be as wide as the name in it (#268).
  It is the layout the text is drawn with: wrapping, fallback fonts,
  inline tags, icons, line spacing and the current language's string, at
  any HUD size, and with no window too (`Headless`, a dedicated server).
  A box of the measured size holds its text on the same lines; measure a
  rich one, with `[size]` or `[b]` tags, again when the HUD size or the
  display's scale changes. The guide's UI page builds a chat with it
  (decision d168).

### Changed
- A wrapped text's line that passes its width by less than a 1024th of the
  text's size (0.016 pixels at 16) now fits, so that a box of a text's own
  size never breaks it. A line that missed its width by that little keeps
  the word it used to send to the next.
- A language switched in a fixed or late hook is drawn that same frame, as
  one switched in the frame's tick is; keyed texts followed a frame late.
- A game that lays out thousands of different strings no longer makes the
  text on the screen be shaped again each time the layout cache fills:
  what is drawn every frame stays in it.
