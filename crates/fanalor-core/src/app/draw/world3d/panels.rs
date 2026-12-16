//! The UI panels' pictures: each [`UiPanel3D`]'s UI laid out on it,
//! batched and hashed every frame, and drawn into a texture the engine
//! made for it only when the hash moved — before the frame's shots, which
//! show it on the panel's quad.

use std::collections::hash_map::{DefaultHasher, Entry};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use fanalor_assets::{Atlases, Fonts, Handle, Textures};
use fanalor_ecs::{Entity, World};
use fanalor_render::{Layer, Renderer, Texture};
use fanalor_scene::draw3d::PanelPictures3D;
use fanalor_scene::sprite::sheets::Sheets;
use fanalor_scene::ui::panel3d;
use fanalor_scene::{ui, SpriteBatch, UiControls, UiLayout, UiPanel3D};

use super::super::parts::mesh_draws;

#[cfg(test)]
mod tests;

/// The side, in pixels, a gone panel's texture is parked at.
const PARKED: u32 = 1;

/// What drawing the panels keeps from frame to frame.
#[derive(Debug, Default)]
pub(in crate::app) struct UiPanels {
    /// Each panel's texture and what was last drawn into it.
    drawn: HashMap<Entity, Drawn>,
    /// The textures of panels gone, for the next panel made: a handle is
    /// never freed, so one is kept rather than lost — parked at 1 × 1, so
    /// a panel closed holds no picture's memory.
    spare: Vec<Handle<Texture>>,
    /// What was said about which panel last frame: said again only after
    /// a frame it did not hold.
    said: HashSet<(Entity, &'static str)>,
    /// What holds this frame.
    now: HashSet<(Entity, &'static str)>,
    /// Panels seen this frame, kept for its allocation.
    seen: HashSet<Entity>,
    /// How many times a panel's texture was drawn.
    draws: u64,
}

/// One panel's texture.
#[derive(Debug, Clone, Copy)]
struct Drawn {
    /// The texture the engine made for it.
    texture: Handle<Texture>,
    /// The key of the UI last drawn into it; `None` before a first draw,
    /// after a resize or a lost device, or when what it shows can change
    /// with no key moving — another picture drawn every frame.
    key: Option<u64>,
    /// Whether it holds a picture: drawn at least once.
    shown: bool,
}

/// What a frame's panels are drawn with.
pub(in crate::app) struct PanelSources<'a> {
    /// The images, glyph atlas and made targets.
    pub textures: &'a mut Textures,
    /// The atlases sprites cut their frames from.
    pub atlases: &'a Atlases,
    /// The fonts texts are shaped with.
    pub fonts: &'a mut Fonts,
    /// The faces buttons wear.
    pub controls: &'a UiControls,
}

impl UiPanels {
    /// Draws every panel of `world` whose UI changed since it was last
    /// drawn into its texture — made, or taken from a gone panel's, at its
    /// picture's size — and lets go of the textures of panels gone.
    pub fn draw(&mut self, world: &World, renderer: &mut Renderer, mut sources: PanelSources<'_>) {
        self.seen.clear();
        self.now.clear();
        if ui::root::has_panels(world) {
            let _scope = fanalor_profile::scope("ui panels");
            self.draw_each(world, renderer, &mut sources);
        }
        std::mem::swap(&mut self.said, &mut self.now);
        let device = renderer.context().device();
        let (seen, spare, textures) = (&self.seen, &mut self.spare, &mut *sources.textures);
        self.drawn.retain(|panel, drawn| {
            let kept = seen.contains(panel);
            if !kept {
                textures.resize_target(device, drawn.texture, PARKED, PARKED);
                spare.push(drawn.texture);
            }
            kept
        });
    }

    /// Forgets what each texture holds, so each is drawn again: after the
    /// device was made again, which made them empty.
    pub fn forget_drawn(&mut self) {
        for drawn in self.drawn.values_mut() {
            drawn.key = None;
            drawn.shown = false;
        }
    }

    /// How many times a panel's texture was drawn this session.
    pub fn draws(&self) -> u64 {
        self.draws
    }

    fn draw_each(
        &mut self,
        world: &World,
        renderer: &mut Renderer,
        sources: &mut PanelSources<'_>,
    ) {
        let PanelSources {
            textures,
            atlases,
            fonts,
            controls,
        } = sources;
        let (textures, atlases, fonts, controls) =
            (&mut **textures, *atlases, &mut **fonts, *controls);
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        fanalor_scene::text::prepare_panels(world, fonts);
        fonts.upload(textures, &device, &queue);
        let white = renderer.white_bind_group().clone();
        for (entity, panel) in world.query::<UiPanel3D>() {
            let Some(picture) = panel.picture() else {
                self.warn(entity, "no picture", || {
                    format!(
                        "the UI panel on {entity:?} is {} × {} m at {} pixels a metre: \
                         no picture; it is not drawn",
                        panel.size.x, panel.size.y, panel.pixels_per_metre
                    )
                });
                continue;
            };
            if let Some(asked) = picture.shrunk_from {
                self.warn(entity, "shrunk", || {
                    format!(
                        "the UI panel on {entity:?} asks {} × {} pixels; drawn {} × {}, \
                         at most {} a side",
                        asked.x,
                        asked.y,
                        picture.pixels.x,
                        picture.pixels.y,
                        UiPanel3D::MAX_PIXELS
                    )
                });
            }
            self.seen.insert(entity);
            let (width, height) = (picture.pixels.x, picture.pixels.y);
            let drawn = match self.drawn.entry(entity) {
                Entry::Occupied(drawn) => drawn.into_mut(),
                Entry::Vacant(slot) => {
                    let texture = match self.spare.pop() {
                        Some(texture) => texture,
                        None => textures.insert_target(&device, "ui-panel", width, height),
                    };
                    slot.insert(Drawn {
                        texture,
                        key: None,
                        shown: false,
                    })
                }
            };
            if textures.resize_target(&device, drawn.texture, width, height) {
                drawn.key = None;
            }
            let layout = UiLayout::panel(world, entity, picture.points);
            let sheets = Sheets::new(atlases, &*textures).with_fonts(fonts);
            let batch = ui::mesh::batch(world, sheets, &layout, picture.scale, controls);
            let key = key_of(&batch, textures);
            if drawn.shown && key.is_some() && key == drawn.key {
                continue;
            }
            let Some(output) = textures.made_target(drawn.texture) else {
                continue;
            };
            let mesh = batch.upload(&device, &queue);
            let draws = mesh_draws(&batch, textures, &white);
            renderer.render_ui_texture(
                output,
                Layer {
                    mesh: mesh.as_ref(),
                    draws: &draws,
                },
            );
            drawn.key = key;
            drawn.shown = true;
            self.draws += 1;
        }
    }

    /// Says `what` about `panel` once while it holds: again after a frame
    /// it did not.
    fn warn(&mut self, panel: Entity, what: &'static str, message: impl FnOnce() -> String) {
        self.now.insert((panel, what));
        if !self.said.contains(&(panel, what)) {
            log::warn!("{}", message());
        }
    }
}

impl PanelPictures3D for UiPanels {
    fn picture(&self, panel: Entity) -> Option<Handle<Texture>> {
        self.drawn
            .get(&panel)
            .filter(|drawn| drawn.shown)
            .map(|drawn| drawn.texture)
    }
}

/// What a panel's picture is drawn from: its batch and the revision of
/// every texture the batch names — `None` when one is a picture drawn
/// again every frame (a render texture, a panel's, its own included) that
/// no key follows.
fn key_of(batch: &SpriteBatch, textures: &Textures) -> Option<u64> {
    let mut hasher = DefaultHasher::new();
    panel3d::digest(batch).hash(&mut hasher);
    for texture in batch.ranges.iter().filter_map(|range| range.texture) {
        if textures.render_texture(texture).is_some() || textures.made_target(texture).is_some() {
            return None;
        }
        textures.revision_of(texture).hash(&mut hasher);
    }
    Some(hasher.finish())
}
