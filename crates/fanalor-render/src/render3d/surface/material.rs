//! A standard surface on the GPU: its uniform block and its textures,
//! bound once and drawn by every instance naming it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use super::compose::CUSTOM_TEXTURES;
use super::custom::{CustomImage, CustomShading};
use super::key::AlphaClass;
use super::layouts::{SurfaceLayouts, CUSTOM_BLOCK_BINDING, CUSTOM_TEXTURE_BINDING};
use super::shader::SurfaceShader;
use super::slots::OwnSlots;
use super::standard::StandardSurface;
use super::uniform::SurfaceUniform;
use crate::material::BLOCK_SIZE;
use crate::texture::{Texture, TextureUse};

/// The views every surface binds: the five standard slots, then the first
/// four custom ones. A material naming more than four textures binds more
/// ([`SurfaceMaterial3D::more_views`]).
pub const SURFACE_VIEWS: usize = 5 + CUSTOM_TEXTURES;

/// What each material is told apart by: a shadow drawn of one is not
/// another's.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The images a standard surface samples, each optional: an empty slot
/// binds white, which leaves its factor as it is (a missing normal map
/// leaves the vertex normal).
///
/// **Colour space**: the base colour and the emissive texture are colour,
/// sampled through the sRGB view so they reach the shader linear; the
/// metallic-roughness, normal and occlusion textures are data, sampled
/// through the raw view so their bytes arrive as written ("Data textures"
/// in docs/api-notes/wgpu.md). Decoding a normal map from sRGB bends
/// every normal; nothing reports it. A custom surface's own textures say
/// which they are ([`CustomImage::space`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct SurfaceTextures<'a> {
    /// RGBA colour, multiplying `base_color`.
    pub base_color: Option<&'a Texture>,
    /// G roughness, B metallic, multiplying their factors.
    pub metallic_roughness: Option<&'a Texture>,
    /// A tangent-space normal, `(0.5, 0.5, 1)` straight out.
    pub normal: Option<&'a Texture>,
    /// R: how much ambient reaches the point.
    pub occlusion: Option<&'a Texture>,
    /// RGB colour, multiplying `emissive`.
    pub emissive: Option<&'a Texture>,
    /// A custom surface's own, in the order its shader names them: its
    /// first four. The rest, up to
    /// [`MAX_CUSTOM_TEXTURES`](super::MAX_CUSTOM_TEXTURES), are handed
    /// beside this ([`SurfaceMaterial3D::with_more`]).
    pub custom: [Option<CustomImage<'a>>; CUSTOM_TEXTURES],
}

impl SurfaceTextures<'_> {
    /// No textures: every factor as it is.
    pub const NONE: Self = Self {
        base_color: None,
        metallic_roughness: None,
        normal: None,
        occlusion: None,
        emissive: None,
        custom: [None; CUSTOM_TEXTURES],
    };

    /// Whether any of them — or of `more`, the custom ones past the first
    /// four — shows a render target, whose pixels change under it.
    fn any_drawn_into(&self, more: &[Option<CustomImage<'_>>]) -> bool {
        let standard = [
            self.base_color,
            self.metallic_roughness,
            self.normal,
            self.occlusion,
            self.emissive,
        ];
        let own = self.custom.iter().chain(more).flatten().map(|i| i.texture);
        standard
            .into_iter()
            .flatten()
            .chain(own)
            .any(Texture::is_drawn_into)
    }

    /// Every view in binding order, as an opaque surface samples them:
    /// [`views_for`](Self::views_for) one.
    pub fn views(&self, white: &wgpu::TextureView) -> [wgpu::TextureView; SURFACE_VIEWS] {
        self.views_for(&StandardSurface::DEFAULT, white)
    }

    /// Every view in binding order, as `surface` samples them, white for an
    /// empty slot: colour through each texture's sRGB view, data through its
    /// raw one, and each with the levels made for what the slot reads
    /// ([`Texture::view_for`]) — which for a colour `surface`'s alpha mode
    /// decides.
    pub fn views_for(
        &self,
        surface: &StandardSurface,
        white: &wgpu::TextureView,
    ) -> [wgpu::TextureView; SURFACE_VIEWS] {
        let view = |texture: Option<&Texture>, read_as| {
            texture.map_or(white, |t| t.view_for(read_as)).clone()
        };
        let standard = [
            view(self.base_color, surface.base_color_use()),
            view(self.metallic_roughness, TextureUse::Data),
            view(self.normal, TextureUse::Normal),
            view(self.occlusion, TextureUse::Data),
            view(self.emissive, TextureUse::Color),
        ];
        std::array::from_fn(|i| match i.checked_sub(standard.len()) {
            None => standard[i].clone(),
            Some(c) => self.custom[c]
                .as_ref()
                .map_or(white, |image| image.view_for(surface))
                .clone(),
        })
    }
}

/// A surface made for drawing: its blocks uploaded and bound with its
/// textures against [`SurfaceLayouts::material`], and what picks its
/// pipeline — its shader, its alpha mode and whether it is double-sided.
/// A standard surface's shader is [`SurfaceShader::standard`], its custom
/// block zeroed.
///
/// Made once per material and kept by whoever caches materials (the frame
/// keeps one per material handle and remakes it when the material or one
/// of its textures changes: [`views`](Self::views) are what it compares).
#[derive(Debug)]
pub struct SurfaceMaterial3D {
    id: u64,
    shadow_is_live: bool,
    bind_group: wgpu::BindGroup,
    alpha: AlphaClass,
    double_sided: bool,
    views: [wgpu::TextureView; SURFACE_VIEWS],
    /// The views past `views`: none, or as many as [`OwnSlots::more`].
    more: Vec<wgpu::TextureView>,
    /// What it samples them through: another once the anisotropy changes.
    sampler: wgpu::Sampler,
    surface: StandardSurface,
    shader: Arc<SurfaceShader>,
    custom: Option<CustomShading>,
}

impl SurfaceMaterial3D {
    /// `surface` with `textures`, shaded by `custom` (the standard shader
    /// for `None`), bound against `layouts`. A shader's textures past the
    /// four `textures` holds are white, said once in the log: [`with_more`](Self::with_more).
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &SurfaceLayouts,
        surface: &StandardSurface,
        textures: &SurfaceTextures<'_>,
        custom: Option<&CustomShading>,
    ) -> Self {
        Self::with_more(device, queue, layouts, surface, textures, &[], custom)
    }

    /// [`new`](Self::new) with `more`: the shader's textures after the four
    /// of [`SurfaceTextures::custom`], in the order it names them, a missing
    /// one white. Bound only when the shader names more than four: any
    /// other material's group 1 is as [`new`](Self::new) makes it. Those past
    /// [`MAX_CUSTOM_TEXTURES`](super::MAX_CUSTOM_TEXTURES) in all are left
    /// out, as no shader can name them.
    pub fn with_more(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &SurfaceLayouts,
        surface: &StandardSurface,
        textures: &SurfaceTextures<'_>,
        more: &[Option<CustomImage<'_>>],
        custom: Option<&CustomShading>,
    ) -> Self {
        let block = SurfaceUniform::new(surface, textures.normal.is_some());
        let buffer = crate::upload_buffer(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("surface"),
                contents: bytemuck::bytes_of(&block),
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        let custom_block = custom.map_or([0; BLOCK_SIZE], |c| c.block);
        let custom_buffer = crate::upload_buffer(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("surface-custom"),
                contents: &custom_block,
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        let slots = slots(custom);
        if let (Some(custom), true) = (custom, more.is_empty() && slots.more() > 0) {
            custom.shader.say_short();
        }
        let views = textures.views_for(surface, &layouts.white);
        let shader = custom.map_or_else(SurfaceShader::standard, |c| Arc::clone(&c.shader));
        let alpha = AlphaClass::of(surface.alpha);
        // An opaque surface that moves nothing casts its mesh's shape,
        // whatever its colour does.
        let shaped = shapes_its_shadow(alpha, &shader);
        let shadow_is_live = shaped && (shader.reads_frame() || textures.any_drawn_into(more));
        let more = more_views(slots, surface, more, &layouts.white);
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&layouts.sampler),
            },
        ];
        let (standard, own) = views.split_at(5);
        entries.extend(
            standard
                .iter()
                .enumerate()
                .map(|(i, view)| wgpu::BindGroupEntry {
                    binding: 2 + i as u32,
                    resource: wgpu::BindingResource::TextureView(view),
                }),
        );
        entries.push(wgpu::BindGroupEntry {
            binding: CUSTOM_BLOCK_BINDING,
            resource: custom_buffer.as_entire_binding(),
        });
        entries.extend(
            own.iter()
                .chain(&more)
                .enumerate()
                .map(|(i, view)| wgpu::BindGroupEntry {
                    binding: CUSTOM_TEXTURE_BINDING + i as u32,
                    resource: wgpu::BindingResource::TextureView(view),
                }),
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("surface"),
            layout: &slots.layout(device, layouts),
            entries: &entries,
        });
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            shadow_is_live,
            bind_group,
            alpha,
            double_sided: surface.double_sided,
            views,
            more,
            sampler: layouts.sampler.clone(),
            surface: *surface,
            shader,
            custom: custom.cloned(),
        }
    }

    /// What tells it from every other material made this session: one made
    /// again for an edit is another.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Whether what it casts may change though neither it nor its mesh
    /// does: it is cut out, or its vertices moved, by something that reads
    /// the time ([`SurfaceShader::reads_frame`]) or a picture a camera draws
    /// into. Such a caster's shadow is drawn every frame.
    pub fn shadow_is_live(&self) -> bool {
        self.shadow_is_live
    }

    /// Whether what it casts depends on more of it than its sides: it is
    /// cut out, or moves its vertices. Any other's shadow is its mesh's
    /// shape, whatever its colour, textures or shader.
    pub(in crate::render3d) fn shapes_its_shadow(&self) -> bool {
        shapes_its_shadow(self.alpha, &self.shader)
    }

    /// The shader it is drawn through: what, with its alpha and sides,
    /// picks its pipeline.
    pub fn shader(&self) -> &Arc<SurfaceShader> {
        &self.shader
    }

    /// Group 1 of a surface pipeline.
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// What its alpha does to the pipeline.
    pub fn alpha(&self) -> AlphaClass {
        self.alpha
    }

    /// Whether both faces are drawn.
    pub fn double_sided(&self) -> bool {
        self.double_sided
    }

    /// The numbers it was made from.
    pub fn surface(&self) -> &StandardSurface {
        &self.surface
    }

    /// The texture views it binds, in binding order: whether it is still
    /// the material `surface` and `textures` would make.
    pub fn views(&self) -> &[wgpu::TextureView; SURFACE_VIEWS] {
        &self.views
    }

    /// The views it binds after [`views`](Self::views): none for a material
    /// whose shader names four textures of its own or fewer.
    pub fn more_views(&self) -> &[wgpu::TextureView] {
        &self.more
    }

    /// Whether it is what [`new`](Self::new) would make of `surface`,
    /// `textures` and `custom` now: the same numbers, shader and block, and
    /// the same views — a texture reloaded under its handle, or given the
    /// levels this surface wants, has a new one — sampled the same way.
    pub fn is_current(
        &self,
        layouts: &SurfaceLayouts,
        surface: &StandardSurface,
        textures: &SurfaceTextures<'_>,
        custom: Option<&CustomShading>,
    ) -> bool {
        self.is_current_with_more(layouts, surface, textures, &[], custom)
    }

    /// [`is_current`](Self::is_current) for a material made
    /// [`with_more`](Self::with_more).
    pub fn is_current_with_more(
        &self,
        layouts: &SurfaceLayouts,
        surface: &StandardSurface,
        textures: &SurfaceTextures<'_>,
        more: &[Option<CustomImage<'_>>],
        custom: Option<&CustomShading>,
    ) -> bool {
        self.surface == *surface
            && self.custom.as_ref() == custom
            && self.sampler == layouts.sampler
            && self.views == textures.views_for(surface, &layouts.white)
            && self.more == more_views(slots(custom), surface, more, &layouts.white)
    }
}

/// [`SurfaceMaterial3D::shapes_its_shadow`], of a surface of `alpha` drawn
/// through `shader`.
fn shapes_its_shadow(alpha: AlphaClass, shader: &SurfaceShader) -> bool {
    alpha == AlphaClass::Mask || shader.moves_vertices()
}

/// The slots of a material shaded by `custom`: its shader's, the standard
/// one's four for `None`.
fn slots(custom: Option<&CustomShading>) -> OwnSlots {
    custom.map_or(OwnSlots::Four, |c| c.shader.slots())
}

/// The views `slots` has past the first four as `surface` samples them,
/// white for a slot `more` has
/// no image for: none when it has only four.
fn more_views(
    slots: OwnSlots,
    surface: &StandardSurface,
    more: &[Option<CustomImage<'_>>],
    white: &wgpu::TextureView,
) -> Vec<wgpu::TextureView> {
    (0..slots.more())
        .map(|i| {
            let image = more.get(i).and_then(Option::as_ref);
            image.map_or(white, |image| image.view_for(surface)).clone()
        })
        .collect()
}
