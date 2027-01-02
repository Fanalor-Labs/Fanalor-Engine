//! The 3D pass: one depth-tested, instanced draw of a [`Scene3D`] into a
//! shot's [`Targets3D`].

use super::ambient_occlusion::{OcclusionGpu, OcclusionPass, OcclusionTargets};
use super::decals::DecalPass3D;
use super::depth::DEPTH_CLEAR;
use super::frame_group::frame_group;
use super::grid::{GridPipeline, GridUniform};
use super::hdr::Hdr3D;
use super::instance_buffer::upload_instances;
use super::kept_groups::KeptGroups;
use super::lighting::{FrameUniform3D, Lighting3D, LightsUniform3D, Sky3D};
use super::particles::ParticlePipeline;
use super::scene::Scene3D;
use super::shadow::{ShadowMap3D, ShadowPass3D};
use super::skin::JointPalettes3D;
use super::sky::SkyPipeline;
use super::sky_light::EnvironmentMap3D;
use super::surface::{SurfaceBank, SurfaceLayouts};
use super::targets::Targets3D;

mod draws;

use draws::{draw_meshes, key, Around, Between};

/// Records a [`Scene3D`]: its skins' palettes uploaded and its shadow's
/// cascades and its lamps' tiles drawn first ([`ShadowPass3D`]), its decals'
/// pictures put in their atlas, its ambient occlusion made where the targets
/// have one, then clears
/// colour and depth, uploads the view, the lights and the instances, then
/// one instanced draw per [`MeshDraw3D`], each through its material's
/// pipeline variant — the sky, when there is one, after the
/// opaque and masked and before the blended, and the editor's grid after
/// it — lit by the scene's environment map when it has one; and an
/// instanced draw an emitter for its particles, among the blended.
///
/// Owns what persists between frames — the surface pipelines, the sky's,
/// the shadow pass and its map, the frame's uniforms and the instance
/// buffer (grown, never shrunk); the targets are
/// the shot's, the materials and the environment map the caller's. Every call writes its buffers
/// before its own submit, so one pass serves one shot per submit
/// (`Queue::write_buffer` lands at the next submit, for every draw of it).
#[derive(Debug)]
pub struct Pass3D {
    bank: SurfaceBank,
    frame_buffer: wgpu::Buffer,
    lights_buffer: wgpu::Buffer,
    /// What the last shot's ambient occlusion is read by: the block, and
    /// what was written to it.
    occlusion_block: (wgpu::Buffer, OcclusionGpu),
    /// Made the first time targets have ambient occlusion.
    occlusion: Option<OcclusionPass>,
    /// How many shots it has drawn the ambient occlusion of.
    occlusions_drawn: u64,
    /// Group 0, by the ids of the environment map and of the ambient
    /// occlusion it binds; all let go with the shadow map
    /// or the decals' atlas they bind.
    groups: KeptGroups<(Option<u64>, Option<u64>)>,
    /// Whether a panorama sky with no environment map was said.
    panorama_warned: bool,
    /// What group 0 and the shadow pass are made against: the frame's
    /// layout the sky is built with too, the shadow sampler, the map bound
    /// when there is no shadow.
    layouts: SurfaceLayouts,
    shadow: ShadowPass3D,
    /// Made the first time a scene has a sky.
    sky: Option<SkyPipeline>,
    /// Made the first time a scene has a grid.
    grid: Option<GridPipeline>,
    /// Made the first time a scene has particles.
    particles: Option<ParticlePipeline>,
    decals: DecalPass3D,
    instances: Option<wgpu::Buffer>,
    /// How many tiles of the lamps' shadows it has drawn in all.
    lamp_tiles_drawn: u64,
    /// The scene's skins, uploaded before the shadow so both passes read
    /// them.
    palettes: JointPalettes3D,
}

impl Pass3D {
    /// A pass drawing into targets of `hdr`'s format and samples, its
    /// materials bound against `layouts`.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts, hdr: Hdr3D) -> Self {
        let bank = SurfaceBank::new(device, layouts, hdr.format, hdr.samples);
        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame-3d"),
            size: size_of::<FrameUniform3D>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lights_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lights-3d"),
            size: size_of::<LightsUniform3D>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Zeroed as it is made, as wgpu makes every buffer.
        let occlusion_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("occlusion-3d"),
            size: size_of::<OcclusionGpu>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let decals = DecalPass3D::new(device);
        Self {
            bank,
            frame_buffer,
            lights_buffer,
            occlusion_block: (occlusion_buffer, OcclusionGpu::NONE),
            occlusion: None,
            occlusions_drawn: 0,
            groups: KeptGroups::new(),
            panorama_warned: false,
            layouts: layouts.clone(),
            shadow: ShadowPass3D::new(device, layouts),
            sky: None,
            grid: None,
            particles: None,
            decals,
            instances: None,
            lamp_tiles_drawn: 0,
            palettes: JointPalettes3D::new("joint-palettes-3d"),
        }
    }

    /// The format and samples it draws.
    pub fn hdr(&self) -> Hdr3D {
        Hdr3D {
            format: self.bank.format(),
            samples: self.bank.samples(),
        }
    }

    /// How many pipeline variants it holds.
    pub fn pipelines(&self) -> usize {
        self.bank.len()
    }

    /// How many surface shaders it holds modules of.
    pub fn shaders(&self) -> usize {
        self.bank.shaders()
    }

    /// How many tiles of the point and spot lights' shadows it has drawn
    /// since it was made: a still scene's second frame adds none.
    pub fn lamp_tiles_drawn(&self) -> u64 {
        self.lamp_tiles_drawn
    }

    /// How many shots it has drawn the ambient occlusion of, or the depth
    /// alone, since it was made: none while it is off.
    pub fn occlusions_drawn(&self) -> u64 {
        self.occlusions_drawn
    }

    /// The shadow map the last shot's shadows were drawn into, while it
    /// is kept.
    pub fn shadow_map(&self) -> Option<&ShadowMap3D> {
        self.shadow.map()
    }

    /// Records `scene` into `targets`, made for [`hdr`](Self::hdr): colour
    /// cleared to `scene.clear` and resolved when multisampled, depth
    /// cleared to the far plane.
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets3D,
        scene: &Scene3D<'_>,
    ) {
        if targets.hdr() != self.hdr() {
            log::error!(
                "3D targets of {:?} drawn by a pass for {:?}; skipped (a renderer bug)",
                targets.hdr(),
                self.hdr()
            );
            return;
        }
        self.palettes
            .upload(device, queue, &self.layouts.skin, scene.skins);
        let shadow = self
            .shadow
            .record(device, queue, encoder, scene, &self.palettes);
        self.lamp_tiles_drawn += shadow.lamp_tiles as u64;
        let environment = scene.environment;
        let sky_id = environment.map(EnvironmentMap3D::id);
        let atlas_remade = self.decals.record(device, queue, encoder, &scene.decals);
        if shadow.remade || atlas_remade {
            self.groups.clear();
        }
        let occlusion = targets.occlusion();
        let mut group = |occlusion: Option<&OcclusionTargets>| {
            let key = (sky_id, occlusion.map(OcclusionTargets::id));
            self.groups.get(key, || {
                frame_group(
                    device,
                    &self.layouts,
                    (&self.frame_buffer, &self.lights_buffer),
                    self.shadow.map(),
                    environment,
                    &self.decals,
                    (&self.occlusion_block.0, occlusion),
                )
            })
        };
        let main_group = group(occlusion.map(|(_, targets)| targets));
        // What the depth is drawn by: it cannot read what is made from it.
        let depth_group = occlusion.map(|_| group(None));
        let block = occlusion.map_or(OcclusionGpu::NONE, |(look, targets)| {
            OcclusionGpu::new(&scene.view, targets.height(), look)
        });
        if block != self.occlusion_block.1 {
            self.occlusion_block.1 = block;
            queue.write_buffer(&self.occlusion_block.0, 0, bytemuck::bytes_of(&block));
        }
        // A panorama is drawn from the map; with none there is nothing to
        // draw (a caller bug, said once).
        let unmapped =
            matches!(scene.lighting.sky, Some(Sky3D::Panorama { .. })) && environment.is_none();
        if unmapped && !self.panorama_warned {
            self.panorama_warned = true;
            log::error!("a panorama sky with no environment map; no sky drawn (a caller bug)");
        }
        let last_level = environment.map(EnvironmentMap3D::last_level);
        let clear = [scene.clear.r, scene.clear.g, scene.clear.b, scene.clear.a].map(|c| c as f32);
        let frame = FrameUniform3D::new(&scene.view, &scene.lighting, clear, scene.time)
            .with_sky_cube(last_level.unwrap_or(0.0));
        queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame));
        // Cascades that were not drawn are not read: the map bound may be
        // another shot's.
        let lights = if shadow.drawn || scene.lighting.shadow.is_none() {
            LightsUniform3D::new(&scene.lighting)
        } else {
            LightsUniform3D::new(&Lighting3D {
                shadow: None,
                ..scene.lighting.clone()
            })
        };
        let lights = lights
            .with_lamps(self.shadow.lamp_block())
            .with_sky_cube(last_level)
            .with_cascade_tint(scene.overlay.cascade_tint);
        queue.write_buffer(&self.lights_buffer, 0, bytemuck::bytes_of(&lights));
        let drawn_sky = scene.lighting.sky.filter(|_| !unmapped);
        if drawn_sky.is_some() && self.sky.is_none() {
            let hdr = self.hdr();
            self.sky = Some(SkyPipeline::new(
                device,
                (&self.layouts.frame, &self.layouts.sky.panorama),
                hdr.format,
                hdr.samples,
            ));
        }
        let grid = scene
            .overlay
            .grid
            .map(|grid| GridUniform::new(&grid))
            .filter(GridUniform::draws);
        if let Some(uniform) = &grid {
            let hdr = self.hdr();
            let pipeline = self.grid.get_or_insert_with(|| {
                GridPipeline::new(device, &self.layouts.frame, hdr.format, hdr.samples)
            });
            pipeline.write(queue, uniform);
        }
        let drawn_particles = !scene.particles.draws.is_empty();
        if drawn_particles {
            let hdr = self.hdr();
            self.particles
                .get_or_insert_with(|| ParticlePipeline::new(device, &self.layouts, hdr))
                .write(device, queue, scene, occlusion.map(|(_, targets)| targets));
        }
        let instances = upload_instances(
            "instances-3d",
            device,
            queue,
            &mut self.instances,
            scene.instances,
        );
        self.bank.begin();
        for draw in scene.draws {
            self.bank.prepare(device, key(draw), draw.material.shader());
        }
        if let (Some(occlusion), Some(group)) = (occlusion, &depth_group) {
            self.occlusion
                .get_or_insert_with(|| OcclusionPass::new(device, &self.layouts))
                .record(
                    device,
                    encoder,
                    occlusion,
                    &self.occlusion_block.0,
                    scene,
                    (group, instances, &self.palettes),
                );
            self.occlusions_drawn += 1;
        }

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pass-3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.color(),
                depth_slice: None,
                resolve_target: targets.resolve(),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(scene.clear),
                    // Resolved, the samples are read by nothing.
                    store: if targets.resolve().is_some() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: targets.depth(),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                    // Nothing after the pass reads it yet.
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &main_group, &[]);
        let panorama = match (drawn_sky, environment) {
            (Some(Sky3D::Panorama { .. }), Some(map)) => map.sky_group(),
            _ => &self.layouts.sky.no_panorama,
        };
        let sky = drawn_sky
            .and(self.sky.as_ref())
            .map(|pipeline| (pipeline, panorama));
        let between = Between {
            sky,
            grid: grid.and(self.grid.as_ref()),
        };
        draw_meshes(
            &mut pass,
            &self.bank,
            scene,
            instances,
            &self.palettes,
            &Around {
                between,
                particles: self.particles.as_ref().filter(|_| drawn_particles),
            },
        );
    }
}
