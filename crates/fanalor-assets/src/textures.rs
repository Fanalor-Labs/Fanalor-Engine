//! Textures, keyed by the path a scene file names them with.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use fanalor_gltf::Limits;
use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{BindGroup, BindGroupLayout, Device, Queue};
use fanalor_render::{Filter, Texture};

use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;
use crate::placeholder;
use crate::store::Assets;

mod access;
mod decode;
mod generated;
mod image_size;
mod layers;
mod levels;
mod made_target;
mod preload;
mod provided;
mod recreate;
mod reload;
mod render_texture;

pub(crate) use decode::{decode_file, decode_picture, Picture};
pub use image_size::image_size;
pub use layers::TextureLayers;
pub use preload::DecodedTexture;
pub use render_texture::{
    is_render_texture, RenderTexture, RenderTextureFile, RENDER_TEXTURE_SUFFIX,
};

/// Loads textures from an asset root and hands out shared handles to them.
///
/// Two entities naming one PNG get one handle and therefore one GPU texture.
/// That is the whole point of the type.
pub struct Textures {
    root: PathBuf,
    store: Assets<Texture>,
    by_path: HashMap<AssetPath, Handle<Texture>>,
    placeholder: Handle<Texture>,
    /// The layout every bind group below is created against. Cloning is
    /// cheap — `wgpu::BindGroupLayout` is reference-counted internally — and
    /// keeping it here is what lets `load` create a bind group for a texture
    /// loaded long after construction without the caller re-supplying the
    /// layout the pipeline was built with.
    layout: BindGroupLayout,
    /// One bind group per handle in `store`, inserted the moment the texture
    /// is. A handle that resolves in `store` but not here would be a bug at
    /// load time rather than the render-time validation panic it would
    /// otherwise surface as.
    bind_groups: HashMap<Handle<Texture>, BindGroup>,
    /// The same textures bound through their linear view, for those used as
    /// data — a normal map — rather than colour. Kept beside `bind_groups`,
    /// entry for entry: one PNG can be both, and decoding it from sRGB as a
    /// normal map would bend every normal.
    raw_bind_groups: HashMap<Handle<Texture>, BindGroup>,
    /// Handles holding the checker because their file would not load, until
    /// a reload repairs them. Asked by a caller that uses a texture as data
    /// (a normal map), for which the checker's pixels would be nonsense.
    broken: HashSet<Handle<Texture>>,
    /// How every image is filtered when it does not land 1:1 on pixels: the
    /// project's choice, Godot's `default_texture_filter` — `Nearest` for
    /// pixel art.
    filter: Filter,
    /// The format a render texture is made in: the one the sprite pipeline
    /// draws into.
    target_format: fanalor_render::wgpu::TextureFormat,
    /// The targets render textures are drawn into, by the handle sprites
    /// show them through.
    targets: HashMap<Handle<Texture>, RenderTexture>,
    /// The targets the engine draws into with no file behind them — UI
    /// panels' — by the handle they are shown through.
    made_targets: HashMap<Handle<Texture>, fanalor_render::RenderTarget>,
    /// The pixels each generated texture was last given: all
    /// [`recreate`](Self::recreate) has to make it from.
    generated: HashMap<Handle<Texture>, recreate::Generated>,
    /// Handles holding an image a model provided, no file of their own, by
    /// the caps that model was read under.
    provided: HashMap<Handle<Texture>, Limits>,
    /// How many times pixels were put under each handle that already had
    /// some: see [`revision_of`](Self::revision_of).
    revisions: HashMap<Handle<Texture>, u64>,
    /// The levels asked for of pictures loaded without them.
    levels: levels::LateLevels,
    /// The textures with layers.
    layers: layers::Layers,
}

impl Textures {
    /// Builds a store rooted at `root`, with the placeholder already in it.
    ///
    /// `layout` must be the same object the sprite pipeline was built with —
    /// a bind group is only valid against the layout it was created from.
    pub fn new(
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        root: impl Into<PathBuf>,
    ) -> Self {
        let mut store = Assets::new();
        let texture = placeholder_texture(device, queue);
        let bind_group = texture.create_bind_group(device, layout);
        let raw_bind_group = texture.create_raw_bind_group(device, layout);
        let placeholder = store.insert(texture);

        let mut bind_groups = HashMap::new();
        bind_groups.insert(placeholder, bind_group);
        let mut raw_bind_groups = HashMap::new();
        raw_bind_groups.insert(placeholder, raw_bind_group);

        Self {
            root: root.into(),
            store,
            by_path: HashMap::new(),
            placeholder,
            layout: layout.clone(),
            bind_groups,
            raw_bind_groups,
            broken: HashSet::new(),
            filter: Filter::Linear,
            target_format: fanalor_render::wgpu::TextureFormat::Rgba8UnormSrgb,
            targets: HashMap::new(),
            made_targets: HashMap::new(),
            generated: HashMap::new(),
            provided: HashMap::new(),
            revisions: HashMap::new(),
            levels: levels::LateLevels::default(),
            layers: layers::Layers::default(),
        }
    }

    /// Filters every image loaded from now on with `filter`. Set before
    /// anything loads, as a project setting is.
    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
    }

    /// The filter images are loaded with.
    pub fn filter(&self) -> Filter {
        self.filter
    }

    /// Makes render textures in `format`: the format the renderer's sprite
    /// pipeline draws into, or a camera could not draw into them.
    pub fn set_target_format(&mut self, format: fanalor_render::wgpu::TextureFormat) {
        self.target_format = format;
    }

    /// The handle for `path`, loading it if this is the first time.
    ///
    /// Infallible on purpose: a scene naming a texture that will not load must
    /// still open and still draw. A failure logs once and returns the
    /// placeholder, and that answer is cached like any other — otherwise a
    /// broken path re-reads the disk and warns on every frame it is drawn.
    ///
    /// The picture alone, as 2D draws it. A 3D surface wants its smaller
    /// levels too: [`load_for`](Self::load_for).
    pub fn load(&mut self, device: &Device, queue: &Queue, path: &AssetPath) -> Handle<Texture> {
        self.load_for(device, queue, path, &[])
    }

    /// Caches `texture` under `path` — or, when it failed, a private
    /// placeholder, logged once — and returns its handle.
    pub(crate) fn admit(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        texture: Result<Texture, AssetError>,
    ) -> Handle<Texture> {
        let handle = match texture {
            Ok(texture) => self.insert(device, texture),
            Err(e) => {
                log::warn!("{e}; drawing the missing-texture checker instead");
                self.insert_broken(device, queue)
            }
        };
        self.by_path.insert(path.clone(), handle);
        handle
    }

    /// A private texture holding the placeholder's pixels, under its own
    /// handle.
    ///
    /// Not the shared [`Self::placeholder`] handle. A sprite stores the handle
    /// it was given and nothing re-resolves it, so if every broken path shared
    /// one handle, repairing one of them would mean overwriting the texture all
    /// the others are also drawing — and hot reload could never fix a typo. Its
    /// own slot costs 256 bytes of pixels.
    fn insert_broken(&mut self, device: &Device, queue: &Queue) -> Handle<Texture> {
        let texture = placeholder_texture(device, queue);
        let handle = self.insert(device, texture);
        self.broken.insert(handle);
        handle
    }

    /// Whether `handle` holds the checker in place of a file that would not
    /// load. A reload that succeeds repairs it.
    pub fn is_broken(&self, handle: Handle<Texture>) -> bool {
        self.broken.contains(&handle)
    }

    /// Stores `texture` under a new handle, with both its bind groups.
    pub(crate) fn insert(&mut self, device: &Device, texture: Texture) -> Handle<Texture> {
        let bind_group = texture.create_bind_group(device, &self.layout);
        let raw_bind_group = texture.create_raw_bind_group(device, &self.layout);
        let handle = self.store.insert(texture);
        self.bind_groups.insert(handle, bind_group);
        self.raw_bind_groups.insert(handle, raw_bind_group);
        handle
    }

    /// Puts `texture` under `handle` in place of what was there, with fresh
    /// bind groups: the old ones still name the old texture's views, so
    /// swapping the texture alone would change nothing the GPU can see.
    pub(crate) fn swap(&mut self, device: &Device, handle: Handle<Texture>, texture: Texture) {
        self.put(device, handle, texture);
        // Real pixels now, whatever was there before.
        self.broken.remove(&handle);
        self.levels.forget(handle);
        *self.revisions.entry(handle).or_default() += 1;
    }

    /// The half of [`swap`](Self::swap) that is all there is to do for a
    /// texture of the same pixels.
    fn put(&mut self, device: &Device, handle: Handle<Texture>, texture: Texture) {
        let bind_group = texture.create_bind_group(device, &self.layout);
        let raw_bind_group = texture.create_raw_bind_group(device, &self.layout);
        let slot = self
            .store
            .get_mut(handle)
            .expect("Textures never removes, so every handle it issued resolves");
        *slot = texture;
        self.bind_groups.insert(handle, bind_group);
        self.raw_bind_groups.insert(handle, raw_bind_group);
    }

    /// A count that moves whenever `handle`'s pixels change under it — a
    /// file reloaded, a generated texture replaced, a model's image
    /// provided, a device made again — so a picture drawn from it and kept
    /// (a UI panel's) knows to be drawn again; 0 for one never changed. A
    /// new texture under a new handle moves nothing: whatever shows it
    /// names another handle.
    pub fn revision_of(&self, handle: Handle<Texture>) -> u64 {
        self.revisions.get(&handle).copied().unwrap_or(0)
    }

    /// Reads, decodes and uploads one file, with the levels `uses` read.
    fn read(
        &self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        uses: &[TextureUse],
    ) -> Result<Texture, AssetError> {
        let picture = decode_picture(&self.root, path, uses)?;
        self.upload(device, queue, path, &picture)
    }

    /// Uploads what [`decode_picture`] produced.
    pub(crate) fn upload(
        &self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        Picture { image, levels }: &Picture,
    ) -> Result<Texture, AssetError> {
        Texture::from_levels(device, queue, path.as_str(), image, levels, self.filter).map_err(
            |source| AssetError::Decode {
                path: self.root.join(path.as_str()),
                source,
            },
        )
    }

    /// Whether `path` has been asked for already.
    pub(crate) fn is_loaded(&self, path: &AssetPath) -> bool {
        self.by_path.contains_key(path)
    }

    pub(crate) fn root_path(&self) -> &Path {
        &self.root
    }
}

/// The magenta-and-black checker, uploaded.
///
/// A free function because both the store's seed and every failed path need
/// one, and the second of those runs on a `&mut self` that already exists.
fn placeholder_texture(device: &Device, queue: &Queue) -> Texture {
    Texture::from_rgba8(
        device,
        queue,
        "missing-texture",
        &placeholder::rgba(),
        placeholder::SIZE,
        placeholder::SIZE,
        // Nearest so the checks stay hard-edged. Filtering them into a magenta
        // smear makes the failure look like a design choice.
        Filter::Nearest,
    )
    .expect("the placeholder's pixel count matches its declared size")
}
