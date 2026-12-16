//! 3D IK (stage 176): a hundred two-bone limbs, each a hip, a knee and a
//! foot under its own rig, reaching a target with the knee towards a pole
//! — a crowd's legs on uneven ground. Timed as a frame runs it: last
//! frame's turns put back, every limb gathered, sorted and solved.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{resolve_parents, set_parent, world_matrix_3d};
use fanalor_scene::ik3d::Ik3D;
use fanalor_scene::{Name, SceneId, Transform3D, TwoBoneIk3D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

/// How many limbs.
const LIMBS: usize = 100;

pub(super) fn benches() -> Vec<Bench> {
    vec![Bench::new(format!("ik3d/{LIMBS}-limbs"), 30.0, |config| {
        let (mut world, feet) = crowd();
        let mut ik = Ik3D::new();
        ik.apply(&mut world);
        if let Some(why) = unreached(&world, &feet) {
            return Outcome::Failed(why);
        }
        measure(config, 1, iter(|| ik.apply(&mut world))).into()
    })]
}

fn spawn(world: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Name::new(name));
    world.insert(e, Transform3D::from_translation(at));
    if let Some(parent) = parent {
        set_parent(world, e, parent).expect("a plain reparent");
    }
    e
}

/// `LIMBS` rigs in a row: each a 0.45 m thigh and a 0.42 m shin hanging
/// straight, its foot's target in reach a little forward and up, by an
/// amount that differs limb to limb, and a pole ahead of the knee.
/// Answers the world and each foot with its target.
fn crowd() -> (World, Vec<(Entity, Entity)>) {
    let mut world = World::new();
    let mut feet = Vec::with_capacity(LIMBS);
    for n in 0..LIMBS {
        let x = n as f32 * 0.5;
        let rig = spawn(&mut world, "Rig", None, Vec3::new(x, 0.0, 0.0));
        let hip = spawn(&mut world, "Hip", Some(rig), Vec3::new(0.0, 1.0, 0.0));
        let knee = spawn(&mut world, "Knee", Some(hip), Vec3::new(0.0, -0.45, 0.0));
        let foot = spawn(&mut world, "Foot", Some(knee), Vec3::new(0.0, -0.42, 0.0));
        let lift = (n % 10) as f32 * 0.02;
        let target = spawn(
            &mut world,
            "Target",
            Some(rig),
            Vec3::new(0.05, 0.2 + lift, -0.1 - lift),
        );
        spawn(&mut world, "Pole", Some(rig), Vec3::new(0.0, 0.6, -2.0));
        world.insert(
            foot,
            TwoBoneIk3D {
                target: "Target".to_owned(),
                pole: Some("Pole".to_owned()),
                ..TwoBoneIk3D::default()
            },
        );
        feet.push((foot, target));
    }
    resolve_parents(&mut world);
    (world, feet)
}

/// Why the solve did not do its work: a foot not at its target.
fn unreached(world: &World, feet: &[(Entity, Entity)]) -> Option<String> {
    feet.iter().find_map(|&(foot, target)| {
        let at = world_matrix_3d(world, foot).translation;
        let want = world_matrix_3d(world, target).translation;
        let off = (at - want).length();
        (off > 1e-3).then(|| format!("a foot is {off} m from its target"))
    })
}
