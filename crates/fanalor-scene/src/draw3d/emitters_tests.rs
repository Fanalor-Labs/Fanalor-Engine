//! The draw list over emitters: one draw each, among the blended by depth,
//! culled, tinted with their world, and left out while an image is not
//! there.

use std::collections::HashMap;

use fanalor_assets::{AssetPath, Handle, Meshes, TextureSizes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, UVec2, Vec3};
use fanalor_render::render3d::{ParticleBlend3D, View3D};
use fanalor_render::Texture;

use super::{DrawList3D, Merged3D, SpriteImages3D, Stores3D};
use crate::{particles3d, ParticleEmitter3D, SceneId, Sprite3D, SpriteAlpha3D, Transform3D};

struct Images(HashMap<AssetPath, Handle<Texture>>);

impl TextureSizes for Images {
    fn size(&self, _: Handle<Texture>) -> Option<UVec2> {
        Some(UVec2::splat(64))
    }

    fn placeholder(&self) -> Handle<Texture> {
        Handle::forge(0, 0)
    }
}

impl SpriteImages3D for Images {
    fn find(&self, path: &AssetPath) -> Option<Handle<Texture>> {
        self.0.get(path).copied()
    }
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

fn images() -> Images {
    Images(HashMap::from([
        (path("pane.png"), Handle::forge(1, 0)),
        (path("puff.png"), Handle::forge(2, 0)),
    ]))
}

/// At the origin looking down −Z, 90° high, square.
fn view() -> View3D {
    View3D::perspective(
        Affine3A::IDENTITY,
        std::f32::consts::FRAC_PI_2,
        1.0,
        0.1,
        None,
    )
}

/// Ten still particles at `at`.
fn puff(world: &mut World, at: Vec3, emitter: ParticleEmitter3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    let mut emitter = ParticleEmitter3D {
        emitting: false,
        speed: (0.0, 0.0),
        acceleration: Vec3::ZERO,
        lifetime: (5.0, 5.0),
        ..emitter
    };
    emitter.burst(10);
    world.insert(e, emitter);
    particles3d::advance_where(world, 0.01, |other| other == e);
    e
}

/// A blended sprite at `at`: a glass pane.
fn pane(world: &mut World, at: Vec3) {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    world.insert(
        e,
        Sprite3D {
            alpha: SpriteAlpha3D::Blend,
            ..Sprite3D::new(path("pane.png"))
        },
    );
}

fn rebuilt(world: &World, merged: &[Merged3D<'_>], target: Option<Handle<Texture>>) -> DrawList3D {
    let images = images();
    let mut meshes = Meshes::new();
    let mut list = DrawList3D::default();
    let stores = Stores3D {
        images: Some(&images),
        target,
        ..Stores3D::new(&mut meshes, None)
    };
    list.rebuild_merged(world, merged, &view(), stores, None);
    list
}

fn depth(z: f32) -> Vec3 {
    Vec3::new(0.0, 0.0, -z)
}

#[test]
fn an_emitter_is_one_draw_placed_among_the_blended_by_depth() {
    let mut world = World::new();
    for z in [3.0, 5.0, 7.0, 9.0] {
        pane(&mut world, depth(z));
    }
    puff(&mut world, depth(6.0), ParticleEmitter3D::default());
    puff(&mut world, depth(2.0), ParticleEmitter3D::default());
    puff(&mut world, depth(6.5), ParticleEmitter3D::default());
    puff(&mut world, depth(20.0), ParticleEmitter3D::default());
    let list = rebuilt(&world, &[], None);
    assert!(!list.is_empty());
    // The panes at 9 and 7 in one draw, those at 5 and 3 in another: split
    // once where two emitters are, and nowhere else.
    let counts: Vec<usize> = list.draws.iter().map(|d| d.instances.len()).collect();
    assert_eq!(counts, [2, 2]);
    let drawn: Vec<(f32, u32, usize)> = list
        .particle_draws
        .iter()
        .map(|d| {
            let first = &list.particles[d.instances.start as usize];
            (-first.position[2], d.before, d.instances.len())
        })
        .collect();
    assert_eq!(
        drawn,
        [(20.0, 0, 10), (6.5, 1, 10), (6.0, 1, 10), (2.0, 2, 10)]
    );
}

#[test]
fn an_opaque_draw_is_never_after_an_emitter_and_a_world_of_emitters_is_drawn() {
    let mut world = World::new();
    puff(&mut world, depth(6.0), ParticleEmitter3D::default());
    let alone = rebuilt(&world, &[], None);
    assert!(alone.draws.is_empty() && !alone.is_empty());
    let cube = world.spawn();
    world.insert(cube, Transform3D::from_translation(depth(2.0)));
    world.insert(
        cube,
        crate::MeshInstance3D::new(fanalor_assets::BuiltinMesh::Cube),
    );
    let list = rebuilt(&world, &[], None);
    assert_eq!(list.draws.len(), 1);
    assert_eq!(list.particle_draws[0].before, 1, "after the cube");
}

#[test]
fn one_out_of_sight_or_with_nothing_alive_is_no_draw() {
    let mut world = World::new();
    puff(&mut world, Vec3::Z * 5.0, ParticleEmitter3D::default());
    puff(&mut world, Vec3::X * 90.0, ParticleEmitter3D::default());
    let e = world.spawn();
    world.insert(e, Transform3D::from_translation(depth(3.0)));
    world.insert(e, ParticleEmitter3D::default());
    let list = rebuilt(&world, &[], None);
    assert!(list.is_empty() && list.particles.is_empty());
}

#[test]
fn its_image_is_drawn_once_there_and_never_into_itself() {
    let mut world = World::new();
    let with = |raw: &str| ParticleEmitter3D {
        texture: Some(path(raw)),
        blend: ParticleBlend3D::Additive,
        ..ParticleEmitter3D::default()
    };
    puff(&mut world, depth(5.0), with("puff.png"));
    puff(&mut world, depth(6.0), with("not-loaded-yet.png"));
    let list = rebuilt(&world, &[], None);
    assert_eq!(list.particle_draws.len(), 1);
    let draw = &list.particle_draws[0];
    assert_eq!(draw.texture, Some(Handle::forge(2, 0)));
    assert_eq!(draw.blend, ParticleBlend3D::Additive);
    assert_eq!(list.particles[0].flags, 0, "no dot");
    assert!(rebuilt(&world, &[], Some(Handle::forge(2, 0))).is_empty());
}

#[test]
fn a_merged_world_s_emitters_are_drawn_tinted_and_where_it_is_put() {
    let mut side = World::new();
    puff(&mut side, depth(5.0), ParticleEmitter3D::default());
    puff(
        &mut side,
        depth(5.0),
        ParticleEmitter3D {
            world_space: false,
            ..ParticleEmitter3D::default()
        },
    );
    let merged = Merged3D::new(&side, 3)
        .with_tint([0.5, 1.0, 1.0, 1.0])
        .with_placement(Affine3A::from_translation(Vec3::Y));
    let list = rebuilt(&World::new(), &[merged], None);
    assert_eq!(list.particle_draws.len(), 2);
    for particle in &list.particles {
        assert!((particle.middle() - Vec3::new(0.0, 1.0, -5.0)).length() < 1e-4);
        assert_eq!(particle.color[0], 0.5);
    }
}

#[test]
fn a_broken_transform_draws_nothing_and_says_so() {
    let mut world = World::new();
    let e = puff(
        &mut world,
        depth(5.0),
        ParticleEmitter3D {
            world_space: false,
            ..ParticleEmitter3D::default()
        },
    );
    assert!(!rebuilt(&world, &[], None).is_empty());
    world.insert(e, Transform3D::from_translation(Vec3::splat(f32::NAN)));
    assert!(rebuilt(&world, &[], None).is_empty());
}
