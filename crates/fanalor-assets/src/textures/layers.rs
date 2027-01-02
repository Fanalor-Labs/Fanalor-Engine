//! Textures with layers: several files in one, for a surface that reads them
//! as a `texture_2d_array`
//! (docs/decisions/189-a-materials-texture-may-hold-layers.md).
//!
//! One is its files in order, and what they are read as, and is shared by
//! every material naming the same. The first file that reads says how large
//! it is, the others are resized to it; one that does not read is the
//! missing-texture checker in its own layer, white where the layers are
//! numbers, as a picture's slot is. What was resized or missing is said once.
//!
//! It is made where it is first drawn, its files decoded across the pool, or
//! ahead of that and off the frame by a scene that loads
//! ([`load_ahead`](Textures::load_ahead)). Anything else — another use of
//! files there is a texture of, a file changed for one of another size — is
//! made a layer at a time off the frame (`layers/making.rs`), what there is
//! drawn meanwhile.

mod make;
mod making;
mod reload;

use std::collections::{HashMap, HashSet};

use fanalor_gltf::Limits;
use fanalor_jobs::JobPool;
use fanalor_render::texture::{LayeredTexture, TextureUse};
use fanalor_render::wgpu::{Device, Queue};

use super::Textures;
use crate::material::SurfaceTexturePaths;
use crate::path::AssetPath;
use make::{Files, Plan};
use making::Making;

/// How many textures a list of files keeps, one for each thing it is read as:
/// a mask's cutoff in motion reads it as another each frame.
const KEPT: usize = 4;

/// How many frames ago "lately" is, for a texture to be let go when a list
/// has more than [`KEPT`].
const LATELY: u64 = 8;

/// How many frames a list no material names is kept unasked for: what the
/// inspector drew of a list being edited. Some seconds.
const KEPT_FOR: u64 = 600;

/// How many frames apart those are looked for.
const SWEPT_EVERY: u64 = 120;

/// A texture with layers, as a material names it: its files in order, an
/// empty one white, and what they are read as.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TextureLayers {
    /// The files, from layer 0.
    pub images: Vec<Option<AssetPath>>,
    /// What the surface reads them as.
    pub read_as: TextureUse,
}

impl TextureLayers {
    /// What [`SurfaceTexturePaths::layer_uses`] answers one as, of its own.
    pub fn of((images, read_as): (&[Option<AssetPath>], TextureUse)) -> Self {
        Self {
            images: images.to_vec(),
            read_as,
        }
    }
}

/// The textures with layers a store holds, and those under way.
#[derive(Debug, Default)]
pub(super) struct Layers {
    made: HashMap<Vec<Option<AssetPath>>, Vec<Made>>,
    making: Vec<Making>,
    /// Lists whose resized and missing files were said.
    said: HashSet<Vec<Option<AssetPath>>>,
    /// Counts the frames: [`Textures::sweep_layers`].
    frame: u64,
}

/// One texture of a list of files.
#[derive(Debug)]
struct Made {
    read_as: TextureUse,
    /// `None` for one this device cannot hold, said.
    texture: Option<LayeredTexture>,
    /// The frame it was last asked for.
    asked: u64,
    /// A file of it changed for one it has to be made again for: drawn until
    /// it is.
    stale: bool,
}

impl Made {
    /// How far off it is for `read_as`, 0 its own; `None` where it cannot
    /// stand in.
    fn distance(&self, read_as: TextureUse) -> Option<u32> {
        self.texture.as_ref()?;
        self.read_as.distance(read_as)
    }
}

impl Layers {
    fn made_for(&self, images: &[Option<AssetPath>], read_as: TextureUse) -> Option<&Made> {
        let mut made = self.made.get(images)?.iter();
        made.find(|made| made.read_as == read_as)
    }

    /// Lets go of everything: the device it is on is gone. What is drawn is
    /// made again where it is asked for.
    pub(super) fn clear(&mut self) {
        self.made.clear();
        self.making.clear();
    }

    /// Keeps `texture` as `of`, and of its list no more than [`KEPT`].
    fn keep(&mut self, of: TextureLayers, texture: Option<LayeredTexture>) {
        let now = self.frame;
        let sets = self.made.entry(of.images).or_default();
        sets.retain(|made| made.read_as != of.read_as);
        while sets.len() >= KEPT {
            let oldest = sets.iter().enumerate().min_by_key(|(_, made)| made.asked);
            match oldest {
                Some((at, made)) if made.asked + LATELY < now => sets.swap_remove(at),
                _ => break,
            };
        }
        sets.push(Made {
            read_as: of.read_as,
            texture,
            asked: now,
            stale: false,
        });
    }

    /// Whether another texture of `images` may be kept.
    fn has_room(&self, images: &[Option<AssetPath>]) -> bool {
        self.made.get(images).is_none_or(|sets| {
            sets.len() < KEPT || sets.iter().any(|made| made.asked + LATELY < self.frame)
        })
    }

    /// Whether what is wrong with the files of `images` has yet to be said:
    /// once.
    fn first_said(&mut self, images: &[Option<AssetPath>]) -> bool {
        !self.said.contains(images) && self.said.insert(images.to_vec())
    }
}

impl Textures {
    /// The texture holding `images` in its layers for a surface reading them
    /// as `read_as`, or until that is made the nearest there is; `None` while
    /// there is none that can stand in, and where the device cannot hold so
    /// many.
    pub fn layers(
        &self,
        images: &[Option<AssetPath>],
        read_as: TextureUse,
    ) -> Option<&LayeredTexture> {
        let sets = self.layers.made.get(images)?.iter();
        sets.filter_map(|made| Some((made.distance(read_as)?, made)))
            .min_by_key(|(distance, _)| *distance)
            .and_then(|(_, made)| made.texture.as_ref())
    }

    /// Whether [`layers`](Self::layers) is what it is to be. What a frame asks
    /// of every texture with layers its surfaces name, which is what keeps it,
    /// and names the others to [`load_layers`](Self::load_layers).
    pub fn has_layers(&mut self, images: &[Option<AssetPath>], read_as: TextureUse) -> bool {
        let now = self.layers.frame;
        let Some(sets) = self.layers.made.get_mut(images) else {
            return false;
        };
        let Some(made) = sets.iter_mut().find(|made| made.read_as == read_as) else {
            return false;
        };
        made.asked = now;
        !made.stale
    }

    /// Makes those of `wanted` there is nothing to draw for, their files
    /// decoded across `jobs`, and asks for the others, which
    /// [`update_levels`](Self::update_levels) makes off the frame.
    pub fn load_layers(
        &mut self,
        device: &Device,
        queue: &Queue,
        wanted: impl IntoIterator<Item = TextureLayers>,
        jobs: &JobPool,
    ) {
        for of in wanted {
            if self.has_layers(&of.images, of.read_as) {
                continue;
            }
            if self.layers(&of.images, of.read_as).is_some() {
                self.ask_layers(of);
            } else {
                self.make_layers(device, queue, of, jobs);
            }
        }
    }

    /// Makes those of `wanted` that are missing now, waiting for them alone:
    /// [`finish_levels`](Self::finish_levels) for textures with layers.
    pub fn finish_layers(
        &mut self,
        device: &Device,
        queue: &Queue,
        wanted: impl IntoIterator<Item = TextureLayers>,
        jobs: &JobPool,
    ) {
        for of in wanted {
            if !self.has_layers(&of.images, of.read_as) {
                self.make_layers(device, queue, of, jobs);
            }
        }
    }

    /// Counts a frame, and now and then lets go of the textures with layers
    /// not asked for in some seconds whose files `named` finds in no material:
    /// what was drawn of a list while it was being edited. Once a frame, after
    /// what it draws is resolved.
    pub fn sweep_layers(&mut self, named: impl Fn(&[Option<AssetPath>]) -> bool) {
        let layers = &mut self.layers;
        layers.frame += 1;
        let now = layers.frame;
        layers.making.iter_mut().for_each(|m| m.take_over(now));
        if !now.is_multiple_of(SWEPT_EVERY) || layers.made.is_empty() {
            return;
        }
        layers.made.retain(|images, sets| {
            sets.iter().any(|made| made.asked + KEPT_FOR >= now) || named(images)
        });
        let Layers { made, said, .. } = layers;
        said.retain(|images| made.contains_key(images));
    }

    /// Makes `of` here and now, across `jobs`.
    fn make_layers(&mut self, device: &Device, queue: &Queue, of: TextureLayers, jobs: &JobPool) {
        self.layers.making.retain(|making| *making.of() != of);
        let files = self.files_of(&of.images);
        let plan = Plan::read(&files, device.limits().max_texture_dimension_2d);
        let mut building = make::Building::new(device, &of, plan.size);
        let layers: Vec<usize> = (0..files.images.len()).collect();
        for some in layers.chunks(super::levels::AT_ONCE) {
            let mut read: Vec<_> = some.iter().map(|&layer| (layer, None)).collect();
            jobs.for_each_chunk_mut(&mut read, 1, |_, chunk| {
                for (layer, made) in chunk {
                    *made = Some(files.layer(*layer, plan.size, of.read_as));
                }
            });
            for (layer, made) in read {
                let made = made.expect("every layer is made before the scope returns");
                building.write(queue, layer, made);
            }
        }
        self.finish_building(of, building);
    }

    /// Keeps what was built, and says what was wrong with its files.
    fn finish_building(&mut self, of: TextureLayers, building: make::Building) {
        let (texture, notes) = building.finish();
        if !notes.is_empty() && self.layers.first_said(&of.images) {
            notes.iter().for_each(|note| log::warn!("{note}"));
        }
        self.layers.keep(of, texture);
    }

    /// `images` with all it takes to read them on any thread.
    fn files_of(&self, images: &[Option<AssetPath>]) -> Files {
        let caps = |path: &AssetPath| {
            let handle = self.by_path_handle(path);
            handle.map_or(Limits::DEFAULT, |handle| self.limits_of(handle))
        };
        let with_caps = |image: &Option<AssetPath>| image.clone().map(|path| (caps(&path), path));
        // A texture has a layer: of a list of none, a white one.
        let images = if images.is_empty() { &[None] } else { images };
        Files {
            root: self.root.clone(),
            images: images.iter().map(with_caps).collect(),
        }
    }
}

impl SurfaceTexturePaths {
    /// Whether one of its textures is `images`.
    pub fn names_layers(&self, images: &[Option<AssetPath>]) -> bool {
        self.custom
            .iter()
            .any(|own| own.images.layers() == Some(images))
    }
}
