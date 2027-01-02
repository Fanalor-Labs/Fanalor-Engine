# egui 0.35 API notes

Same problem, same rule: read the source, not a tutorial.

| Thing | egui 0.35 |
| --- | --- |
| Frame | `Context::run` is gone; `Context::run_ui(input, \|ui\|)` hands out a root `Ui` |
| Glyph coverage | `FontsView::has_glyphs` / `Font::has_glyph` compare *faces*: every glyph in the face holding the replacement character reads as missing (`▶`, `⬛`, `💧` in the defaults). Read the fonts' character maps instead (`FontDefinitions::default().font_data`, `fontdue::Font::lookup_glyph_index`) |
| Icon glyphs | The 3D view's icons (`☀ 💡 📷 🔥 🎯 🔊 👂`) are each in both default emoji faces, `NotoEmoji-Regular` and `emoji-icon-font` (checked against their `cmap` tables in `epaint_default_fonts` 0.35); `👁` (U+1F441) is only in `emoji-icon-font` and `✨` only in `NotoEmoji-Regular` |
| Panels | `SidePanel` and `TopBottomPanel` are merged into `Panel::{left,right,top,bottom}` |
| Panel host | `Panel::show` and `CentralPanel::show` take a `&mut Ui`, not a `&Context` |
| Panel size | `default_size`, not `default_width` / `default_height` |
| Menus | `MenuBar::new().ui(ui, …)`; close an open menu with `ui.close()` |
| Images | `ImageData` has only the `Color` variant; the `Font` one is gone |
| Font atlas deltas | egui sends a managed texture whole once (`ImageDelta::full`, `pos: None`) and then only patches (`pos: Some`) from `TextureAtlas::take_delta`; it is sent whole again when the atlas grows (`TextureAtlas::allocate` doubles its height in `resize_to_min_height` and marks it all dirty) or is recreated (text options changed, or more than 80 % full: `Fonts::begin_pass`). epaint 0.35, `texture_atlas.rs`. A backend made again on a new device must keep its own CPU copy to re-upload it (`EguiBackend::recreate`, decision d158) |
| Widget input | `egui::Image` is inert unless given `.sense(Sense::drag())`; without it the `Response` reports no drag and no hover |
| Scroll | Read `InputState::smooth_scroll_delta`, not the raw one — a `ScrollArea` zeroes it once it has consumed it, which is what scopes the wheel to a panel |
| Pointer position | `Response::hover_pos` is in global screen points; subtract `response.rect.min` for widget-local ones |
| Shortcuts | `InputState::consume_shortcut` matches modifiers *logically* — extra Shift and Alt are ignored, so `Ctrl+Z`'s pattern also accepts `Ctrl+Shift+Z`. Test the most specific one first |
| Colour picker | `color_edit_button_*` edits inside a popup, so its own `Response` is never dragged or focused while the value moves. Its popup id is `ui.auto_id_with("popup")` read *before* the button is allocated; `auto_id_with` does not advance the counter, so the caller can read the same id and ask `Popup::is_id_open` |
| Context menu | `Response::context_menu(\|ui\| …)` opens on a secondary click; close it from inside with `ui.close()` |
| Strokes | `Painter::rect_stroke(rect, radius, stroke, StrokeKind)` takes a `StrokeKind` (`Inside`, `Middle`, `Outside`) |
| Angles | `ui.drag_angle(&mut radians)` edits radians shown as degrees, unwrapped, and marks the response changed only when the degrees moved |
| `DragValue` | bounds with `.range(a..=b)` (not `clamp_range`); `.speed`, `.suffix` as before. A range clamps the value *as shown*, edited or not; `.clamp_existing_to_range(false)` clamps only what the user drags or types (the animator's layer weight, stage 121) |
| Keyboard taken | `Context::egui_wants_keyboard_input()` is true while a text field has focus — the test for "nothing is being typed" |
| Mixed values | `DragValue::custom_formatter(\|_, _\| "—".into())` shows text in place of the number; focused, the text is selected whole, so typing replaces it. `Checkbox::new(..).indeterminate(true)` draws the half-ticked state (the value still toggles on click) |
| Conditional panel | A `Panel` drawn on some frames and not others shifts the automatic ids inside every root-level panel drawn after it, and egui logs `Widget rect … changed id between passes` on each frame it comes or goes. Put an occasional row inside a panel that is always drawn (prefab mode's row is in the toolbar's) |
| Rows that reorder | Key a list's rows by their place, not by what they show or egui's running count: `ui.scope_builder(UiBuilder::new().id(ui.id().with(("row", index))), …)` (an explicit `id` is the child `Ui`'s widget id and seeds its children's). egui's check (`warn_if_rect_changes_id`, egui-0.35.0 `context.rs` 4219–4248) warns `changed id between passes` for a rect only when none of its old ids is still there, at least one old id is gone from the layer, and an old and a new widget share a `parent_id` — the case of a row whose rect another row's count-derived id took. It runs only under `debug_assertions` (`Style::debug.warn_if_rect_changes_id`), and paints a 2-point red outline clipped to `Rect::EVERYTHING`, which a headless test can count (the hierarchy, stage 168) |
| Colour spaces | `color_edit_button_rgb(&mut [f32; 3])` and `color_edit_button_rgba_unmultiplied(&mut [f32; 4])` take **linear** colour and show it in sRGB; `color_edit_button_srgb` takes sRGB bytes (`ui.rs`). A material's linear colours go through the first two |
| Ellipse | `egui::Shape::ellipse_stroke(center, radius: Vec2, stroke)` (epaint 0.35) draws an axis-aligned ellipse; the Network window's interest radius uses it, its map scaling each axis on its own |
| Numpad | egui has no numpad keys: egui-winit maps `KeyCode::Numpad1` and `Digit1` both to `Key::Num1` (`egui-winit` `key_from_key_code`, `Key::from_name`). The 3D view's numpad views are therefore the digit keys of either row — Blender's "emulate numpad", always on (stage 145) |
| Held buttons and drags | `Response::dragged_by(PointerButton::Middle \| Secondary)` and `drag_delta()` work for any button on an image sensed `click_and_drag`; a button held *still* is `InputState::pointer.button_down(button)`, which a drag test misses (the 3D view's fly chord, stage 145) |
| Where a drag began | `Response::drag_started_by(button)` fires a few points after the press (egui's drag threshold); the press itself is `InputState::pointer.press_origin()`, which the 3D gizmo hit-tests so the handle under the press is the one grabbed. `Response::is_pointer_button_down_on()` holds while the press that began on the widget is held, even dragged outside it, and is false once it is let go, wherever the pointer is: the 3D drag ends there (stage 147) |
