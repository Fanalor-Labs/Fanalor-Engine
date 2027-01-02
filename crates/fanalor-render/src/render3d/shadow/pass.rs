//! The shadow pass: the sun's cascades and the lamps' tiles drawn into one
//! map, before the main pass reads it.

use super::cascades::ShadowCascades3D;
use super::casters::ShadowCasters3D;
use super::draw::LightFrame;
use super::holds::{ShadowIdle, ShadowLayers};
use super::lamps::{LampDraws, LampPass, LampShadows3D, LampsGpu};
use super::map::{ShadowMap3D, SHADOW_CLEAR};
use super::settings::MAX_CASCADES;
use crate::render3d::depth_draws::{depth_key, draw_depth};
use crate::render3d::instance_buffer::upload_instances;
use crate::render3d::lighting::FrameUniform3D;
use crate::render3d::scene::Scene3D;
use crate::render3d::skin::JointPalettes3D;
use crate::render3d::surface::{SurfaceBank, SurfaceLayouts};

/// What [`ShadowPass3D::record`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowDrawn {
    /// Whether the cascades were drawn: the main pass may read them.
    pub drawn: bool,
    /// Whether the map was made, made again or let go: the frame's group
    /// binding it must be made again.
    pub remade: bool,
    /// How many of the lamps' tiles were drawn: those whose content the
    /// map did not hold.
    pub lamp_tiles: usize,
}

/// Draws a frame's shadows into their map: owns the map, the shadow
/// pipelines, a frame uniform per light's view and the casters' instances.
#[derive(Debug)]
pub struct ShadowPass3D {
    bank: SurfaceBank,
    layouts: SurfaceLayouts,
    /// A frame uniform and its group per cascade.
    frames: Vec<LightFrame>,
    instances: Option<wgpu::Buffer>,
    map: Option<ShadowMap3D>,
    idle: ShadowIdle,
    lamps: LampPass,
    /// Where the last shot's lamps read their tiles.
    lamp_block: LampsGpu,
    /// Whether a map past the device's limit was asked for and said.
    oversized: bool,
    /// Whether lamps fitted for another map than the sun's were said.
    mismatched: bool,
}

impl ShadowPass3D {
    /// A pass drawing against `layouts`.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        Self {
            bank: SurfaceBank::shadow(device, layouts),
            layouts: layouts.clone(),
            frames: (0..MAX_CASCADES)
                .map(|_| LightFrame::new(device, layouts))
                .collect(),
            instances: None,
            map: None,
            idle: ShadowIdle::default(),
            lamps: LampPass::default(),
            lamp_block: LampsGpu::NONE,
            oversized: false,
            mismatched: false,
        }
    }

    /// The map the last shadow was drawn into, while it is kept.
    pub fn map(&self) -> Option<&ShadowMap3D> {
        self.map.as_ref()
    }

    /// Where the last shot's lamps read their tiles: [`LampsGpu::NONE`]
    /// when none was drawn with one.
    pub(crate) fn lamp_block(&self) -> &LampsGpu {
        &self.lamp_block
    }

    /// Draws `scene`'s shadows: each of the sun's cascades — its layer
    /// cleared to the far face, then its casters — and those of its lamps'
    /// tiles whose content the map does not hold already, a skinned caster
    /// posed by its palette among `palettes` (`scene`'s, uploaded by the
    /// main pass).
    ///
    /// With neither, draws nothing, and lets the map go after
    /// [`KEEP_IDLE_SHOTS`](super::KEEP_IDLE_SHOTS) such shots. A map of
    /// another size, or without a layer now asked for, is made anew, and
    /// every tile drawn again; shadows fitted for a map past the device's
    /// limit are not drawn, said once.
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene3D<'_>,
        palettes: &JointPalettes3D,
    ) -> ShadowDrawn {
        let (sun, lamps) = self.asked(device, scene);
        let asked = ShadowLayers {
            cascades: sun.map_or(0, |s| s.cascades.len().min(MAX_CASCADES)),
            lamps: lamps.is_some(),
        };
        let resolution = sun
            .map(|s| s.resolution)
            .or(lamps.map(LampShadows3D::resolution));
        let remade = self.fit(device, asked, resolution);
        self.lamp_block = LampsGpu::NONE;
        let mut out = ShadowDrawn {
            drawn: false,
            remade,
            lamp_tiles: 0,
        };
        let Some(map) = self.map.as_ref().filter(|_| resolution.is_some()) else {
            return out;
        };
        self.bank.begin();
        let suns = sun.map_or(&[][..], |_| scene.casters.draws);
        let lamps_casters = lamps.map_or(&[][..], |_| scene.casters.lamps.draws);
        for draw in suns.iter().chain(lamps_casters) {
            if let Some(key) = depth_key(draw, self.bank.pass()) {
                self.bank.prepare(device, key, draw.material.shader());
            }
        }
        if let Some(sun) = sun {
            let instances = upload_instances(
                "shadow-casters-3d",
                device,
                queue,
                &mut self.instances,
                scene.casters.instances,
            )
            .map(|buffer| (buffer, scene.casters.instances.len() as u32));
            draw_cascades(
                queue,
                encoder,
                (&self.bank, map, &self.frames),
                (sun, scene.time),
                (&scene.casters, instances, palettes),
            );
            out.drawn = true;
        }
        if let (Some(lamps), Some(layer)) = (lamps, map.lamp_layer()) {
            let draws = LampDraws {
                lamps,
                casters: &scene.casters.lamps,
                skins: scene.skins,
                palettes,
                time: scene.time,
            };
            (self.lamp_block, out.lamp_tiles) = self.lamps.record(
                (device, queue),
                encoder,
                (&self.bank, &self.layouts),
                layer,
                &draws,
            );
        }
        out
    }

    /// The sun's cascades and the lamps `scene` casts by, those that can be
    /// drawn: neither past the device's limit, nor the lamps fitted for
    /// another map than the sun's — a caller's bug, each said once.
    fn asked<'s>(
        &mut self,
        device: &wgpu::Device,
        scene: &'s Scene3D<'_>,
    ) -> (Option<&'s ShadowCascades3D>, Option<&'s LampShadows3D>) {
        let sun = scene.lighting.shadow.as_ref();
        let sun = sun.filter(|s| !s.cascades.is_empty());
        let lamps = scene.lighting.lamp_shadows.as_ref();
        let lamps = lamps.filter(|l| !l.lights().is_empty());
        let limit = device.limits().max_texture_dimension_2d;
        let mut fits = |resolution: u32| {
            let fits = resolution <= limit;
            if !fits && !self.oversized {
                self.oversized = true;
                log::error!(
                    "shadows fitted for a {resolution}² map, past this device's {limit}²; not \
                     drawn (fit them to `Renderer::shadow_resolution`; a caller bug)"
                );
            }
            fits
        };
        let sun = sun.filter(|s| fits(s.resolution));
        let lamps = lamps.filter(|l| fits(l.resolution()));
        if let (Some(sun), Some(other)) = (sun, lamps) {
            if sun.resolution != other.resolution() {
                if !self.mismatched {
                    self.mismatched = true;
                    log::error!(
                        "lamps' tiles fitted for a {}² shadow map beside a sun's for {}²; the \
                         lamps cast nothing (fit both to one size; a caller bug)",
                        other.resolution(),
                        sun.resolution
                    );
                }
                return (Some(sun), None);
            }
        }
        (sun, lamps)
    }

    /// Makes the map hold what `asked` needs at `resolution` (`None` when
    /// nothing is asked), or lets it go; whether it changed.
    fn fit(&mut self, device: &wgpu::Device, asked: ShadowLayers, resolution: Option<u32>) -> bool {
        // Asked for nothing, it stays the size it is; of another size, what
        // it held does not count.
        let size = resolution.or(self.map.as_ref().map(ShadowMap3D::resolution));
        let same = |map: &&ShadowMap3D| Some(map.resolution()) == size;
        let held = self.map.as_ref().filter(same).map(ShadowMap3D::holds);
        let next = self.idle.next(held, asked);
        let (Some(next), Some(size)) = (next, size) else {
            return self.map.take().is_some();
        };
        if held == Some(next) {
            return false;
        }
        self.map = Some(ShadowMap3D::holding(device, size, next));
        self.lamps.forget();
        true
    }
}

/// Clears each of `sun`'s layers of `map` and draws its casters into it,
/// `casters`' instances in `instances`, at `time` seconds (what a cut-out's
/// `surface()` reads).
fn draw_cascades(
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    (bank, map, frames): (&SurfaceBank, &ShadowMap3D, &[LightFrame]),
    (sun, time): (&ShadowCascades3D, f32),
    (casters, instances, palettes): (
        &ShadowCasters3D<'_>,
        Option<(&wgpu::Buffer, u32)>,
        &JointPalettes3D,
    ),
) {
    for (at, (cascade, light)) in sun.cascades.iter().zip(frames).enumerate() {
        let frame = FrameUniform3D::shadow(cascade.view_proj, sun.direction, time);
        light.write(queue, &frame);
        let Some(layer) = map.layer(at) else {
            continue;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow-cascade-3d"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: layer,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(SHADOW_CLEAR),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let Some(instances) = instances else {
            continue;
        };
        light.bind(&mut pass);
        let range = casters.cascades[at].clone();
        let draws = casters
            .draws
            .get(range.start as usize..range.end as usize)
            .unwrap_or_else(|| {
                log::error!(
                    "cascade {at} names caster draws {range:?} of {}; skipped (a draw list bug)",
                    casters.draws.len()
                );
                &[]
            });
        let draws = draws.iter().map(|draw| (draw, draw.instances.clone()));
        draw_depth(&mut pass, bank, instances, palettes, draws);
    }
}
