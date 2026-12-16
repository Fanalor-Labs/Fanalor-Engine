//! One fixed step of the 3D world: find what touches, then solve it away.

use fanalor_assets::Meshes;
use fanalor_ecs::hash::FastSet;
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, Joint3D};

use crate::body::SolverBodies;
use crate::broad;
use crate::constraint::prepare;
use crate::continuous::{self, Predicted};
use crate::events::JointBroken3D;
use crate::integrate::{integrate_positions, integrate_velocities};
use crate::joint::ends::leave_out_joined;
use crate::joint::{
    break_joints, joint_ends, prepare_joints, solve_joints, store_joints, warm_start_joints,
};
use crate::narrow::{Contact3D, PARALLEL_PAIRS};
use crate::params::SolverParams;
use crate::sleep::Settle;
use crate::solve::{apply_restitution, solve, store, warm_start};

mod report;
mod state;

use report::{reported, sides};
pub use state::{StepState, OWN_WORKERS};

/// What a step found.
#[derive(Debug, Clone, Default)]
pub struct Stepped {
    /// Every solid contact it began with, solved or resting.
    pub contacts: Vec<Contact3D>,
    /// Every pair of sides touching ([`crate::events`]): the two, and
    /// whether through a sensor. A pair may be given more than once.
    pub touching: Vec<(Entity, Entity, bool)>,
    /// The joints it loaded past their `break_force` or `break_torque`,
    /// already removed.
    pub broken: Vec<JointBroken3D>,
}

/// Advances `world` by `dt` and returns the contacts it began with.
///
/// TGS Soft (`fanalor-physics2d`'s `step` argues each part): collide once
/// from the start of the step; prepare; sub-step — integrate velocities,
/// warm start, solve with the soft bias, integrate positions, relax
/// without it; restitution; store the impulses. Warm start and relaxation
/// run in every sub-step, which is Box2D v3's loop and 2D's for its joints
/// (2D's contacts do both once per step); why is in the loop below. The
/// contacts describe the step's start, the one-step lag the debug overlay
/// draws in 2D too.
///
/// Sleep ([`crate::sleep`]) wraps it: a sleeper something disturbed
/// wakes before the collide, an island touched by something awake wakes
/// after it, only a contact with an awake dynamic body on one side is
/// solved — the rest keep their impulses warm — and the bodies that rested
/// long enough go to sleep at the end.
///
/// `jobs` is a pool to share — the engine's — for the parallel phases
/// (sweep, narrow phase, prepare); without one, a big step starts the
/// world's own, small one.
pub fn step(
    world: &mut World,
    state: &mut StepState,
    meshes: &Meshes,
    params: &SolverParams,
    gravity: Vec3,
    dt: f32,
    jobs: Option<&JobPool>,
) -> Stepped {
    // A step of no time changes nothing, and dividing the speculative gap
    // by it would be an infinite bias. The cache is left alone: a frame that
    // owed no step must not forget contacts that are still there.
    if !(dt > 0.0 && dt.is_finite()) {
        return Stepped::default();
    }
    let margin = params.margin();
    let shared = jobs.is_some();

    let collide = fanalor_profile::scope("collide 3d");
    let mut placed = state.shapes.place(world, meshes, margin);
    // No joint, no cost: one empty query, and every list below is empty.
    let joints = joint_ends(world, |owner, why| {
        state.warnings.say(owner, Joint3D::NAME, why);
    });
    if params.sleep.enabled {
        state.sleep.wake_disturbed(world, &placed);
        state.sleep.wake_joined(world, &joints);
    } else {
        state.sleep.clear();
    }
    // Asked once: nothing between here and the solve puts a body to sleep.
    let any_asleep = state.sleep.any_asleep();
    // After waking: a sleeper something disturbed may be fast.
    let fast = if params.continuous {
        let sleep = any_asleep.then_some(&state.sleep);
        continuous::predict(world, &mut placed, sleep, gravity, dt)
    } else {
        Predicted::default()
    };
    state.start_jobs(placed.len() >= broad::PARALLEL_COLLIDERS, shared);
    let mut pairs = broad::sweep(&placed, jobs.or(state.jobs.as_ref()));
    leave_out_joined(&mut pairs.pairs, &placed, &joints);
    crate::ragdoll::leave_out_owners(world, &mut pairs.pairs, &placed);
    state.start_jobs(pairs.pairs.len() >= PARALLEL_PAIRS, shared);
    let pool = jobs.or(state.jobs.as_ref());
    let collided = state.narrow.collide(&placed, &pairs.pairs, margin, pool);
    let mut contacts = collided.contacts;
    // A fast body's points further than the margin are about to happen,
    // not touching: solved, never reported. Only a pair with a fast
    // collider can hold one, so only those are looked at, and nothing is
    // copied unless one is there.
    let far: Vec<usize> = collided
        .reaching
        .iter()
        .copied()
        .filter(|&index| contacts[index].separation() > margin)
        .collect();
    fanalor_profile::count("contacts 3d", contacts.len() as f64);
    // Sleep's bookkeeping only while something sleeps: an awake pile pays
    // nothing for it here.
    let resting = if any_asleep {
        // A joint links its bodies as a contact does: one waking wakes the
        // other.
        let links: Vec<(Entity, Entity)> = contacts
            .iter()
            .map(|c| (c.body_a, c.body_b))
            .chain(joints.iter().filter_map(|joint| joint.pair()))
            .collect();
        state.sleep.wake_on_new_contacts(&contacts);
        state.sleep.wake_islands(world, &links);
        // A contact with nothing awake and dynamic on it — a sleeper on the
        // floor, two sleepers in a pile — is not solved: nothing in it moves.
        contacts
            .iter()
            .filter(|contact| {
                !state.sleep.is_awake_dynamic(world, contact.body_a)
                    && !state.sleep.is_awake_dynamic(world, contact.body_b)
            })
            .map(|contact| (contact.a, contact.b))
            .collect()
    } else {
        FastSet::default()
    };
    let only_awake: Vec<Contact3D>;
    let solved: &[Contact3D] = if resting.is_empty() {
        &contacts
    } else {
        only_awake = contacts
            .iter()
            .filter(|contact| !resting.contains(&(contact.a, contact.b)))
            .copied()
            .collect();
        &only_awake
    };
    let touching = sides(reported(&contacts, &far), &collided.sensors, &placed);
    drop(collide);

    let _solve = fanalor_profile::scope("solve 3d");
    let mut bodies = SolverBodies::gather(world, &placed, &state.sleep, &mut state.warnings);
    let h = params.sub_step(dt);
    let mut constraints = std::mem::take(&mut state.constraints);
    prepare(
        &mut constraints,
        solved,
        &bodies,
        params.softness(h),
        &state.impulses,
        params.warm_starting,
        jobs.or(state.jobs.as_ref()),
    );
    let mut joint_constraints = prepare_joints(
        world,
        &bodies,
        &joints,
        h,
        params.warm_starting,
        &mut state.warnings,
    );
    let joint_softness = params.joint_softness(h);
    // Box2D v3's loop, which 2D already runs for its joints: every sub-step
    // warm starts, solves with the bias, moves, then relaxes without it. The
    // accumulated impulse is then one sub-step's, which is what the soft
    // spring's `impulse_scale` leaks against; carried across a whole step
    // instead it is four times that, and a ten-box stack sinks a
    // centimetre per contact under its own weight. Joints go first in each
    // pass, as Box2D's do: a contact then sees the joint's correction.
    // A world with no joint never enters their passes, which are kept out
    // of line (`#[inline(never)]`) so the contact loop compiles as before.
    let jointed = !joint_constraints.is_empty();
    for _ in 0..params.sub_steps.max(1) {
        integrate_velocities(&mut bodies, gravity, h, params.max_rotation);
        // Every sub-step, as the contacts below: with warm starting off a
        // joint starts the step from nothing, but what it gathers in one
        // sub-step is still the next one's to apply — left unapplied, the
        // solve builds on an impulse nobody gave and it grows step by step.
        if jointed {
            warm_start_joints(&joint_constraints, &mut bodies);
        }
        warm_start(&constraints, &mut bodies);
        if jointed {
            solve_joints(&mut joint_constraints, &mut bodies, joint_softness, h, true);
        }
        solve(
            &mut constraints,
            &mut bodies,
            h,
            true,
            params.max_push_speed,
        );
        integrate_positions(&mut bodies, h);
        // Relaxation: the same solve without the bias, and deliberately
        // without moving anything after it.
        if jointed {
            solve_joints(
                &mut joint_constraints,
                &mut bodies,
                joint_softness,
                h,
                false,
            );
        }
        solve(
            &mut constraints,
            &mut bodies,
            h,
            false,
            params.max_push_speed,
        );
    }
    apply_restitution(&mut constraints, &mut bodies, params.restitution_threshold);
    store(&constraints, &mut state.impulses);
    if !resting.is_empty() {
        state.impulses.keep(|pair| resting.contains(&pair));
    }
    state.impulses.commit();
    let stepped: Vec<Entity> = (0..bodies.len())
        .map(|index| bodies.get(index))
        .filter(|body| !body.asleep && body.body_type != BodyType::Static)
        .map(|body| body.entity)
        .collect();
    bodies.scatter(world);
    state.constraints = constraints;
    store_joints(&joint_constraints, world);
    let broken = break_joints(&joint_constraints, world, h);
    if !fast.is_empty() {
        let _sweep = fanalor_profile::scope("sweep 3d");
        // What a fast collider touched at the start is the contacts' to
        // handle: its pairs are all among the reaching ones.
        let touching_pairs: FastSet<(Entity, Entity)> = collided
            .reaching
            .iter()
            .map(|&index| &contacts[index])
            .filter(|contact| contact.separation() <= margin)
            .map(|contact| (contact.a, contact.b))
            .collect();
        continuous::sweep_after(world, &placed, &fast, &touching_pairs);
    }
    // A joint links its two bodies as a contact does: they rest together
    // or not at all, and a driven one keeps its island awake.
    let solved_links: Vec<(Entity, Entity)> = solved
        .iter()
        .map(|c| (c.body_a, c.body_b))
        .chain(joints.iter().filter_map(|joint| joint.pair()))
        .collect();
    let driven: Vec<Entity> = joints
        .iter()
        .filter(|joint| joint.driven)
        .flat_map(|joint| std::iter::once(joint.a).chain(joint.b))
        .collect();
    state.sleep.settle(
        world,
        Settle {
            stepped: &stepped,
            links: &solved_links,
            driven: &driven,
            joints: &joints,
            placed: &placed,
            dt,
        },
        &params.sleep,
    );
    if !far.is_empty() {
        let mut skip = far.iter().copied().peekable();
        let mut index = 0;
        contacts.retain(|_| {
            let keep = skip.next_if_eq(&index).is_none();
            index += 1;
            keep
        });
    }
    Stepped {
        contacts,
        touching,
        broken,
    }
}
