### Added
- **Asset thumbnails drawn per kind and kept on disk** (stage 183,
  docs/decisions/183-a-thumbnail-is-drawn-per-kind-and-kept-on-disk.md):
  the asset browser's tiles show a scene, prefab or model drawn alone
  through a side world (seen from +Z), a surface material on a sphere
  and a sprite material on a sprite, a sky's panorama exposed for its
  own light and tone-mapped small, a sound's waveform and a font's "Aa"
  in its face; a badge until the picture arrives, and for animations.
  One is drawn a frame, asked for only by tiles on screen. Each is kept
  as a 128-pixel PNG in `.fanalor/thumbnails/` beside the asset root
  (git-ignored), under a key over its file and every file it reads — a
  nested prefab, a model's buffers and images, a material's images — so
  a folder seen before is shown whole in its first frame, and an edit to
  any of those files — a model's import settings and the project's
  render settings among them — draws exactly the thumbnails that hold it
  again. A file is read once a session for its key, at most 16 MB of it;
  up to 64 pictures are read from disk a frame. A corrupt file is drawn
  again and said once; a draw that keeps failing is given up on, said
  once; past 64 MB the least recently shown go.
- **`fanalor-core`: `UiFrame::asset_thumbnail(path)`**, the thumbnail's
  UI texture once it is made, and **`UiFrame::thumbnail_stats()`**
  (`ThumbnailStats`: drawn, read, the most drawn in a frame, shown, and
  when the first was asked for and the last arrived;
  `#[non_exhaustive]`). **`Headless::thumbnails(paths)`** asks and makes
  them as a frame does, with no UI. **`THUMBNAIL_CACHE_DIR`** names the
  cache folder.
- **`fanalor-assets`: `EntryKind::of_file(name)`**, the kind a file's
  name says, and **`read_model_files`**, the buffers and images a glTF
  model names, as asset paths.
- **`fanalor-audio`: `peaks(path, columns)`**, a sound's loudest
  sample in each of `columns` spans, folded while it decodes: the
  sound is never held whole.
- **`fanalor-gltf`: `files(bytes, limits)`**, the relative URIs a glTF
  document's buffers and images name, `data:` URIs left out.
- **The editor bridge's `thumbnails`** answers the thumbnails' counts
  (docs/MCP.md).
- **Benchmark `thumbnails/1000-shown`**: a frame of 1000 tiles on
  screen, every picture made.

### Changed
- **Breaking, `fanalor-core`: `UiFrame::model_preview` is gone**
  (stage 183), with the model previews it drew. A model's picture is
  `UiFrame::asset_thumbnail(&path)`, kept on disk; it takes no key and
  no size (128 pixels a side).
- **Breaking, `fanalor-bridge`: `Command` has a `Thumbnails` variant**
  (stage 183). A `match` on it adds the arm.
- `fanalor-core`: after a lost device the texture thumbnails' UI ids
  are pointed at the models' images once those are provided again, not
  at the checker before them (d158's order, now pinned by a test).
