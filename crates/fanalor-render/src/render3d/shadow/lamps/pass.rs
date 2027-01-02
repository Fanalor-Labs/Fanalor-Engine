//! Draws the tiles of a shot whose content no cell holds.

use std::ops::Range;

use super::casters::LampCasters3D;
use super::cells::{LampCells, Placed};
use super::clear::ClearTile;
use super::key::tile_key;
use super::tile::{LampShadows3D, LAMP_GRID};
use super::uniform::LampsGpu;
use crate::render3d::depth_draws::{depth_key, draw_depth};
use crate::render3d::instance::Instance3D;
use crate::render3d::instance_buffer::upload_instances;
use crate::render3d::lighting::FrameUniform3D;
use crate::render3d::shadow::draw::LightFrame;
use crate::render3d::shadow::map::SHADOW_CLEAR;
use crate::render3d::skin::{JointPalette3D, JointPalettes3D};
use crate::render3d::surface::{SurfaceBank, SurfaceLayouts};

/// What a shot's lamps cast: their tiles, the casters of each, the skins
/// those bend by — as they are and as uploaded — and the time.
pub(in crate::render3d::shadow) struct LampDraws<'a> {
    pub lamps: &'a LampShadows3D,
    pub casters: &'a LampCasters3D<'a>,
    pub skins: &'a [JointPalette3D],
    pub palettes: &'a JointPalettes3D,
    pub time: f32,
}

/// Keeps the lamps' layer: what each of its cells holds and what draws
/// into them.
#[derive(Debug, Default)]
pub(in crate::render3d::shadow) struct LampPass {
    cells: LampCells,
    /// Whether the layer is new: cleared whole when first drawn into.
    fresh: bool,
    /// Made with the first tile drawn again.
    clear: Option<ClearTile>,
    /// A light's view for each tile drawn in one shot, made as needed.
    frames: Vec<LightFrame>,
    /// The instances of the tiles drawn, one tile's after another's. Kept
    /// for its storage.
    staging: Vec<Instance3D>,
    instances: Option<wgpu::Buffer>,
}

impl LampPass {
    /// The layer was made again: nothing in it may be read.
    pub fn forget(&mut self) {
        self.cells.clear();
        self.fresh = true;
    }

    /// Draws into `layer` — the lamps', number `at` of the map — each of
    /// `draws`' tiles whose content it does not hold yet, through `bank`,
    /// its pipelines prepared for every caster; what the lit shader reads
    /// them by, and how many were drawn.
    pub fn record(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        (bank, layouts): (&SurfaceBank, &SurfaceLayouts),
        (layer, at): (&wgpu::TextureView, usize),
        draws: &LampDraws<'_>,
    ) -> (LampsGpu, usize) {
        let lamps = draws.lamps;
        let side = lamps.tile_side();
        let keys: Vec<Option<u64>> = lamps
            .tiles()
            .iter()
            .enumerate()
            .map(|(i, tile)| {
                tile_key(tile, side, (i, draws.casters, draws.skins), |draw| {
                    bank.drawn(depth_key(draw, bank.pass())?)
                })
            })
            .collect();
        let placed = self.cells.place(&keys);
        let cells: Vec<usize> = placed.iter().map(|p| p.cell).collect();
        let block = LampsGpu::new(lamps, &cells, at);
        let dirty: Vec<(usize, Placed)> = placed
            .into_iter()
            .enumerate()
            .filter(|(_, p)| p.draw)
            .collect();
        if !dirty.is_empty() {
            self.draw(
                (device, queue),
                encoder,
                (bank, layouts),
                layer,
                draws,
                &dirty,
            );
        }
        (block, dirty.len())
    }

    /// Draws `dirty`, each a tile's index and its cell, in one pass.
    fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        (bank, layouts): (&SurfaceBank, &SurfaceLayouts),
        layer: &wgpu::TextureView,
        draws: &LampDraws<'_>,
        dirty: &[(usize, Placed)],
    ) {
        let LampDraws {
            lamps,
            casters,
            palettes,
            time,
            ..
        } = *draws;
        while self.frames.len() < dirty.len() {
            self.frames.push(LightFrame::new(device, layouts));
        }
        // Only what is drawn goes up: a still tile's casters may be many.
        self.staging.clear();
        let mut runs: Vec<Vec<Range<u32>>> = Vec::with_capacity(dirty.len());
        for ((tile, _), frame) in dirty.iter().zip(&self.frames) {
            let view = &lamps.tiles()[*tile];
            frame.write(
                queue,
                &FrameUniform3D::lamp(view.view_proj, view.position, view.forward, time),
            );
            runs.push(
                casters
                    .of_tile(*tile)
                    .iter()
                    .map(|draw| {
                        let start = self.staging.len() as u32;
                        self.staging.extend_from_slice(casters.instances_of(draw));
                        start..self.staging.len() as u32
                    })
                    .collect(),
            );
        }
        let total = self.staging.len() as u32;
        let instances = upload_instances(
            "lamp-casters-3d",
            device,
            queue,
            &mut self.instances,
            &self.staging,
        );
        let fresh = std::mem::take(&mut self.fresh);
        let clear = self.clear.get_or_insert_with(|| ClearTile::new(device));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow-lamps-3d"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: layer,
                depth_ops: Some(wgpu::Operations {
                    load: if fresh {
                        wgpu::LoadOp::Clear(SHADOW_CLEAR)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let side = lamps.tile_side();
        for (((tile, placed), frame), runs) in dirty.iter().zip(&self.frames).zip(&runs) {
            let cell = placed.cell as u32;
            let (x, y) = (cell % LAMP_GRID * side, cell / LAMP_GRID * side);
            pass.set_viewport(x as f32, y as f32, side as f32, side as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, side, side);
            if !fresh {
                clear.draw(&mut pass);
            }
            let Some(instances) = instances else {
                continue;
            };
            frame.bind(&mut pass);
            let draws = casters.of_tile(*tile).iter().zip(runs.iter().cloned());
            draw_depth(&mut pass, bank, (instances, total), palettes, draws);
        }
    }
}
