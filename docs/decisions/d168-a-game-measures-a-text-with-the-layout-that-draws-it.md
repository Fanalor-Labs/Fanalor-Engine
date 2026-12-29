# A game measures a text with the layout that draws it

Issue #268, from a game's chat: lines of any length, each broken into the
rows it takes, stacked from the foot; and a tag as wide as the name in it.
A `Text` wraps at its `UiRect`'s width when it is drawn, and nothing told
the game how tall that made it — the faces are the loop's, and a tick had
no way to them. The game copied its font's advances into a table and broke
the rows itself, wrong for every letter the table lacked. A patch (0.6.3):
every change is additive.

- **`tick.measure_text(&text, width) -> TextSize`** (`app/measure_text.rs`
  over `fanalor-scene`'s `text/measure.rs`): the text's size in the points
  a `UiRect` is given in, and how many `lines` it takes. `width` is the
  rect's, `None` a rect of any width. `TextSize` is a `#[non_exhaustive]`
  struct, not a `Vec2`: a count of lines is what a "show more" cuts at,
  and a baseline or a line height can join it.
- **The draw's own layout, not a second one.** It is
  `text::shape::layout_at` and the box the pick uses, at the raster size
  the HUD's draw takes (`ui_px` at the frame's `HudScreen` scale, d155,
  d159) and by the one rule for a rect's wrap (`Text::wrap_in`, which the
  mesh now calls too). So shaping, the fallback chain, bidi, UAX #14
  breaks, line spacing and inline tags cannot differ from what is drawn.
  The width is a **rect's**, not an override: a text with no `max_width`
  does not wrap in a rect, so it does not in a measure.
- **Resolved as the frame would resolve it.** A keyed text is the current
  language's string, in that language's fallback fonts — a language
  switched earlier in the same tick included. The measure makes those
  fonts the chain at once, so the strings must follow in the same frame:
  the loop localizes after the frame's tick, as it did, and again after
  the late turn, for a language the fixed or the late hook switched.
  Without the second, that frame drew the old string in the new language's
  fonts, missing every letter they lack; with it a switch from any hook is
  drawn whole in its own frame, measured or not. It costs one more pass
  over the texts, a compare for each keyed one. A face nothing loaded yet
  is loaded (as the draw does it: once, and kept); one that will not load
  is the default face, as drawn. No face at all draws nothing and measures
  as nothing: no size, no lines. An empty text is one empty line, as tall
  as its font — what the layout, the caret and Godot's `Label` make of it.
  A text built in code has no icons resolved until its first draw, which
  needs a device; the measure takes their shapes from the atlas, from the
  image already loaded, or from the file's header (`image_size`, kept in
  `IconShapes` and forgotten on a hot reload).
- **No device needed.** Layout reads a font's file, so `Headless`, a
  dedicated server and a game's tests get the same numbers.
- **A box of the measured size does not break its text.** A rect's width
  comes back through `min + offset`, `max − min` and the scale, a few
  float steps off what was measured; a text wrapping in a rect made for
  it could then lose its last word to a new line. A line may reach a
  1024th of the text's em past its width (`Text::SLACK`, in `wrap_at`),
  for the draw and the measure alike — so `size.x` may pass the width
  asked for by that much. It is a share of the em, not of a pixel: a fixed
  1/64 px was 1.6 % of the em of a world text measured at one pixel an em,
  and let a text break in one place at one scale and in another at the
  next. Bevy and Godot round the measured size up to a whole pixel
  instead, which gives no room at all when the width is whole already.
  It moves an existing text's break only where a line missed its width by
  less than that — 0.016 px at a 16 px em, 0.047 px at 48 — 21 of 20,000
  random wrapped texts, the same share at every size from 12 to 48 px.
  The one exception is a rect narrower than a glyph: each line holds one
  glyph that sticks out, the measured box is as wide as the widest of
  them, and in a rect of that width two thin ones may share a line. Keep
  the width asked with there.
- **Scale.** A plain text's advances and line metrics are linear in the
  raster size, so its size in points is the same at every scale and may be
  kept. A `[size]` run, and the thickening of a `[b]` with no bold face,
  are rounded to the pixel: a rich text is exact at the frame's scale and
  is measured again when that changes. A scale a tick sets is the next
  frame's (d159); that frame's tick measures at it before it is drawn.
- **On `Tick`, taking `&self`.** The issue proposed `tick.ui.measure`.
  `tick.ui` is `&mut UiControls`, a cloneable value of focus and presses
  with no faces, scale or language in it, and its type is public API; the
  measure needs the fonts, the atlases, the locale and the frame's scale
  together, which is what a method on `Tick` is for (`spawn`, `quit`). It
  takes `&self` so that `tick.measure_text(text, …)` works on a text
  borrowed from `tick.world`. Loading a face needs the store mutably, so
  the app's faces and slicings are moved into a `RefCell` for the turn and
  back after it: a move of two structs. A `RefCell<&'a mut Fonts>` in the
  tick would have done without the move and made `Tick<'a>` invariant,
  which a patch may not.
- **Cost.** One hash and compare in the layout cache per call — a hundred
  115-character lines measured again took 26 µs in the dev profile — and
  the draw finds the layout the measure made. The cache held 4096 layouts
  and emptied itself when full, the screen's included; a game trying
  widths could have made every drawn text be shaped again. It still holds
  4096, so its worst case in memory is what it was, but a full one drops
  the 512 or so unused the longest, on a clock that moves every 512
  layouts made. Two generations of 2048 have the same ceiling and were
  rejected: a world drawing more than 2048 texts a frame, which the old
  cache kept whole, would lay many of them out again every frame (in a
  model of both, 1388 of 3000). Past 4096 texts in one frame, any of the
  three starts over.

**The other half: the screen in points** (0.6.4, a game's request). A
measure answers in points, and a game hanging names from shares of the
screen could not ask how many points that is: `tick.input.screen()` is
pixels, and of the three factors between them a tick could read one.

- **`tick.ui.screen()`** is the frame's `HudScreen::points()`, and
  **`tick.ui.pixels_per_point()`** its `scale()`, for a cursor or a finger,
  which the input gives in pixels. Not a second formula: `HudScreen` is
  the one that the layout, the draw, the hit test and `measure_text` read,
  worked out once as the frame starts, and the loop hands its two numbers
  to `UiControls` there (`set_game_screen_at`). So a resize, a display of
  another scale and a HUD size changed between two frames arrive together,
  and a `set_scale` in a tick is seen in the next frame, by the tick as on
  the screen.
- **On `tick.ui`, unlike the measure**: it needs none of the stores that
  kept the measure off `UiControls`, and `tick.ui.scale()`, one of its
  factors, is there. `UiControls` is another crate's, so its setter
  (`set_screen`) is public, documented as the loop's, as `update` and
  `idle` are.
- **The editor's game view** is the screen while the game plays, as for
  the HUD drawn on it. With none — a server, a `Headless` given no screen,
  a size of zero or no number — it is zero points, of one pixel each times
  the HUD size, never an infinity: the area check is the caller's, the division is safe.
- Unity's `Canvas.scaleFactor` with `Screen.width`, Godot's
  `get_viewport_rect().size` (already in stretched units) and Bevy's
  `Window::width()` (logical, before `UiScale`) are this; Godot's shape,
  the size in the unit one lays out in, needs no arithmetic of the game.
- **No `tick.ui.rect(entity)`**: with the screen known a game asks the
  engine's own layout, public since the HUD has one —
  `UiLayout::from_world(tick.world, tick.ui.screen()).rect(entity)`, which
  sees the tick's own changes, as a rect kept from the frame's start would
  not. A whole layout a call: once a tick, not once an element.

**What the engines do.** Unity's `TMP_Text.GetPreferredValues(text, width,
height)` runs TextMesh Pro's own layout and answers a `Vector2` in the
rect's units; `textInfo.lineCount` is apart. Godot's
`Font.get_multiline_string_size(text, alignment, width, font_size, …)` is
the font's, with every style passed again by hand — a `Label`'s own
settings, its language and its theme are the caller's to repeat, which is
how a measure and a draw drift apart; `Label.get_line_count` answers only
once it is laid out. Bevy measures in the UI's layout pass
(`ContentSize`), which a system reads a frame late. Ours is Unity's
shape: the component as it would be drawn, answered on the spot.

**Where it applies.** A text in a `UiRect`, on the screen or on a
`UiPanel3D`: a panel's points are its own, and a plain text is the same
size in them; a rich one may differ by the pixel rounding above, the
panel's scale not being the screen's. A plain text in the world (no
`UiRect`) is measured in its entity's units, through the same layout, and
breaks into the lines it is drawn on: 0 of 20,000 random ones differed,
of 0.1 to 3 units and measured at a scale of 1. A rich one is not exact,
as it is rasterized at its `pixels_per_em`. A text
field is one unwrapped line of what is typed, brackets and all: measure
its `Text` with that content and `rich: false`.

**Patch-safe.** Added: `Tick::measure_text`, `TextSize`,
`text::TextMeasure`, `text::icons::IconShapes`, `fanalor_assets::image_size`
and `fanalor_render::texture::image_size`; in 0.6.4
`UiControls::screen`, `pixels_per_point` and `set_screen`. `Tick` gained a
private field and already had some, so it could not be built outside the
crate; it stays covariant, and was never `Send` nor `Sync`. `UiControls`
gained one too, the same way. No signature, format or dependency changed.

Rejected:

- **`Font.string_size`**, Godot's: every style and the locale repeated by
  the caller; see above.
- **Handing the tick `&mut Fonts`.** The store of the renderer's atlas is
  no game's to clear, and the scale and the language would be left for the
  game to get wrong.
- **`Option<TextSize>`** for a text with no font. It draws nothing and
  takes no room, which is what a zero says; every caller would have
  written that `unwrap_or_default` itself.
- **Rounding the size up to whole points.** A tag would jitter against its
  neighbours as the scale changes, and it does not fix the wrap; see the
  slack above.

**Not yet**:

- **An element that fits its own text** — Unity's `ContentSizeFitter`,
  Godot's containers of minimum sizes. A `UiStack` places children by the
  size their own `UiRect` gives them, and `UiLayout::from_world` is handed
  no fonts, so today the game writes the measured size into the rect, one
  line (the guide's chat). The design to build when a second game asks: a
  component `UiFitText { width: bool, height: bool, padding: Edges }`
  beside a `Text`, `#[non_exhaustive]`; a pass of the loop after the tick
  and `localize` lays the UI out, measures each such text at the width its
  rect came to with this measure, and writes the size into the rect's
  offsets, so the layout itself stays fontless and every reader (draw, hit
  test, editor) sees a plain rect. What it has to settle: a fitter inside
  a fitter (a panel sized by a stack sized by its texts) needs sizes to go
  up the tree as well as down, which is a measure pass over the whole
  layout, not a component; and what a written size does to a scene being
  authored.
- A rich text in the world measured at its own `pixels_per_em`.
- Where a letter is — a caret's stop, a link's box — from a tick.

**Pinned by**:

- `text/measure/tests.rs` (scene): at seven scales, each of eighteen texts
  — one line, wrapped, its own newlines, empty, a trailing newline, only
  newlines, trailing spaces, a word wider than the rect, Arabic, Hebrew
  with Latin, Devanagari, letters no font has, centred, right-aligned and
  spaced, rich, unwrapped, wrapped short of its rect, keyed — measured and
  then drawn through the HUD's mesh in a rect of exactly that size: the
  same glyphs at the same places as in the wide rect, all inside the box;
  the box tight; a plain text's size the same at every scale; a missing
  font, no font, sizes and widths that are no number; icons shaped by
  their atlas frame, by an image's header and by what the text holds; one
  layout for the measure and the draw. Over random words, sizes and
  widths: a wrapped text in the world against `shape::bounds`, and a plain
  one's lines at every scale and in a rect of its measured size.
- `fonts/shaping_tests.rs` (assets): a text used every frame keeps its
  layout while five thousand others are made; one unused is dropped;
  three thousand drawn each frame are all kept beside a hundred new ones;
  never more than 4096.
- `tests/measure_text.rs` (core): through real ticks with no device, the
  guide's chat on a desktop's and a phone's screen at several HUD sizes —
  each line's rect exactly its drawn rows, stacked to the foot; a tag as
  wide as its name keeps it on one line and half a point less does not; a
  keyed text measured in the language chosen that frame, in all three
  hooks; and a language switched and measured in each of the three, to one
  with its own font and back, drawn that frame as measured: its string,
  no glyph missing.
- `tests/ui_screen.rs` (core): a button a tick places by `screen()` in the
  bottom-right corner, clicked in pixels just inside its far and near
  corners and not just past them, on four screens at three HUD sizes; two
  names a share of the screen apart touching or not by the points alone;
  the engine's layout at that size; no screen, no area and no number.
  `app/ui_input/scale_tests.rs`: a resize, a display and a HUD size changed
  between two frames; `app/game_input/tests/hud.rs`: the editor's game view
  and not its window.
