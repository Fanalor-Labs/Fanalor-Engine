# `gltf` 1.4 and `bevy_mikktspace` 1.0 notes

| Thing | `gltf` 1.4.1 / `bevy_mikktspace` 1.0.0 |
| --- | --- |
| Features | `default = [import, utils, names]`; `import` pulls `image`, base64 0.13 and `urlencoding` and reads files. The workspace takes `default-features = false` with `names` and the four `KHR_*` it reads, and not `utils` (below) |
| Parsing | `Gltf::from_slice_without_validation(bytes)` → `Gltf { document, blob }`; `Document::from_json(document.into_json())` validates (`Document::validate` is `pub(crate)`). Validation refuses any `extensionsRequired` not in `gltf_json::extensions::ENABLED_EXTENSIONS` — the enabled `KHR_*` features — as `Unsupported` |
| GLB header | `Glb::from_slice` computes `header.length as usize - 12` unchecked: check `length >= 12` first |
| `utils` reader | `accessor::util::Iter::new` computes `stride * (count - 1) + size` unchecked (`count` 0 underflows) and `debug_assert`s the stride; it does bound the final slice with `get` |
| Wrapper `unwrap`s | `Texture::source`, `Light::kind` (a spot's `spot`), `Document::default_scene`, `Children` — sound only after validation (`light_validate_hook` requires `spot` for a spot) |
| Accessor numbers | `count`, `offset`, view `offset`/`length` are `USize64` cast `as usize` (truncating on wasm32); a view's `byteStride` 0 reads as none |
| `Transform::decomposed` | Divides by the scale's magnitude: a zero-scale matrix yields a NaN rotation |
| `bevy_mikktspace` | No dependencies, `#![forbid(unsafe_code)]`, builds on 1.0.0 (docs.rs failed to). `Geometry` (faces, positions, normals, `tex_coord`, `set_tangent(Option<TangentSpace>, face, vert)`); `generate_tangents(&mut g)`; `TangentSpace::tangent_encoded()` is `[x, y, z, ±1]`. `GenerateTangentSpaceError` has no variants. V is measured upward |

## Animations (stage 154)

| Thing | `gltf` 1.4.1 / `gltf-json` 1.4.1 |
| --- | --- |
| Walking | `document.animations()` (an `ExactSizeIterator`) → `Animation { name(), channels(), samplers() }`; `channel.target()` → `node()` and `property()`: `Property::{Translation, Rotation, Scale, MorphTargetWeights}`; `channel.sampler()` → `interpolation()`, `input()`, `output()` accessors. `Channels` itself has no `len()` |
| Interpolation | `Interpolation::{Linear, Step, CubicSpline}`; the JSON's default is `LINEAR`. A cubic sampler's output holds three values a key: in-tangent, value, out-tangent, in that order |
| Unknown values | `path` and `interpolation` are `Checked<…>`: a string the crate does not know (`"pointer"`, a typo) deserialises as `Checked::Invalid`, and `Document::from_json`'s validation then refuses the **whole document**. `parse/animation.rs::strip_channels` removes such channels from the `Root` first, and resets an orphaned invalid sampler to `STEP` |
| Unchecked target node | `gltf-json`'s `Animation::validate` checks each channel's `sampler` index and validates the samplers (their `input`/`output` are `Index<Accessor>`, bounds-checked), but **never a channel's `target`**: `Channel` has no `Validate`. `gltf`'s `Target::node()` is `.nth(index).unwrap()`, so `"target":{"node":99}` passes `Document::from_json` and panics the first reader. `strip_channels` drops a channel whose node (or sampler) is out of range from the `Root` before the document is made; `node()` is only called after that |
| Other unwraps | `Channel::sampler()` (index validated), `Sampler::input()`/`output()` (validated), `Sampler::interpolation()` and `Target::property()` (`Checked` — `Invalid` stripped first): safe after `strip_channels` and validation |
| `KHR_animation_pointer` | `Target::node` is a required `Index<Node>`, not an `Option`: a pointer channel with no `node` fails deserialisation itself, before any stripping — the file is refused |
| Accessors | input `SCALAR` `FLOAT` (min/max required by the spec, not checked by the crate); output `VEC3` (T, S) or `VEC4` (R), `FLOAT` or normalised integers (`KHR_mesh_quantization`'s rotations), read through our own checked reader (`accessor::read_floats`), never `utils` |
| Appendix C | `LINEAR` rotation is `slerp` the short way (negate one quaternion when their dot is negative); `CUBICSPLINE` is Hermite with each tangent scaled by the segment's span `t₁ − t₀`, a rotation normalised after; `STEP` holds the earlier key. Before the first key the first value, after the last the last |
