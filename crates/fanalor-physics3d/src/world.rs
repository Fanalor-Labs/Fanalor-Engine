//! What the 3D simulation owns between frames.

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::glam::Vec3;
use fanalor_scene::RigidBody3D;

use crate::events::{CollisionEvent3D, JointBroken3D, Touching3D};
use crate::narrow::Contact3D;
use crate::params::SolverParams;
use crate::step::{step, StepState};

/// The 3D physics simulation's own state, beside the ECS.
///
/// The twin of `PhysicsWorld2D`, minus its clock: both worlds step in
/// core's one fixed tick, 2D then 3D (docs/decisions/3d-overview.md,
/// "Physics: `parry3d` geometry, our dynamics"), so the step length is handed in rather than
/// kept twice. What survives a step is here: the tuning, each collider's
/// geometry, parry's per-pair state and the impulses warm starting reads,
/// which bodies sleep, which joints broke, and what touches — so the next step's events are a
/// diff against it.
#[derive(Debug, Default)]
pub struct PhysicsWorld3D {
    params: SolverParams,
    state: StepState,
    contacts: Vec<Contact3D>,
    touching: Touching3D,
    events: Vec<CollisionEvent3D>,
    broken: Vec<JointBroken3D>,
    steps: u64,
}

impl PhysicsWorld3D {
    /// A world with the default tuning.
    pub fn new() -> Self {
        Self::default()
    }

    /// The solver's parameters.
    pub fn params(&self) -> &SolverParams {
        &self.params
    }

    /// The tuning, to change; read from the next step on.
    pub fn params_mut(&mut self) -> &mut SolverParams {
        &mut self.params
    }

    /// What the last step that ran found touching (and about to touch).
    pub fn contacts(&self) -> &[Contact3D] {
        &self.contacts
    }

    /// What began and ended touching during the last step that ran: once
    /// per pair per begin, once per end ([`crate::events`]).
    pub fn events(&self) -> &[CollisionEvent3D] {
        &self.events
    }

    /// The joints the last step that ran broke, already removed from the
    /// world: each once, in the step that broke it.
    pub fn broken_joints(&self) -> &[JointBroken3D] {
        &self.broken
    }

    /// Every pair of sides touching as of the last step.
    pub fn touching(&self) -> &Touching3D {
        &self.touching
    }

    /// Whether `entity` is a body asleep ([`crate::sleep`]).
    pub fn is_asleep(&self, entity: Entity) -> bool {
        self.state.sleep.is_asleep(entity)
    }

    /// How many bodies are asleep.
    pub fn asleep_count(&self) -> usize {
        self.state.sleep.asleep_count()
    }

    /// Wakes `entity` now, rather than waiting for something to disturb it
    /// — for a game that pushes a body through a channel the step does not
    /// see.
    pub fn wake(&mut self, entity: Entity) {
        self.state.sleep.wake(entity);
    }

    /// How many steps have run since the world was made or reset.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Every collider's geometry as the last step built it, or the queries
    /// since: what a query ([`crate::query3d`]) casts against.
    pub fn shapes(&self) -> &crate::colliders::ShapeCache {
        &self.state.shapes
    }

    /// Contact points currently warm-started. For tests and a debug panel.
    pub fn cached_points(&self) -> usize {
        self.state.impulses.len()
    }

    /// Pairs whose bounds overlap, with parry's state kept for each.
    pub fn kept_pairs(&self) -> usize {
        self.state.narrow.len()
    }

    /// Hands over the triangles mesh colliders are built from, as `meshes`
    /// has them now: with them a query or a character's move builds a mesh
    /// collider no step has — in a world with nothing to move none ever
    /// runs — and meets a mesh replaced since as it is. What could not be
    /// built is said here, once.
    ///
    /// A step reads its own; the app calls this before the ticks that ask.
    /// It costs a comparison while no mesh is stored or removed.
    pub fn read_meshes(&mut self, meshes: &Meshes) {
        self.state.shapes.read(meshes);
    }

    /// Whether `world` has anything for a 3D step to move: a 3D body. A
    /// scene of colliders alone, or a 2D scene, is not stepped at all; its
    /// colliders are solid to a character and found by a query all the
    /// same ([`PhysicsWorld3D::read_meshes`]).
    pub fn has_bodies(world: &World) -> bool {
        world.query::<RigidBody3D>().next().is_some()
    }

    /// Whether this world has a step to run on `world`: a body to move, or
    /// pairs still touching from the last step — the last body despawned
    /// must still end what it touched.
    pub fn needs_step(&self, world: &World) -> bool {
        Self::has_bodies(world) || !self.touching.is_empty()
    }

    /// Notes a fixed tick that ran no step: the last step's events are not
    /// this tick's.
    pub fn skip_step(&mut self) {
        self.events.clear();
        self.broken.clear();
    }

    /// What the steps have said about bodies and joints they cannot
    /// simulate as they are, each once.
    pub fn warnings(&self) -> &crate::usable::Warnings {
        &self.state.warnings
    }

    /// Forgets every impulse, pair and shape: for a world that is no longer
    /// the same world — a scene load, the editor's Stop.
    pub fn reset(&mut self) {
        self.state.clear();
        self.contacts.clear();
        self.touching.clear();
        self.events.clear();
        self.broken.clear();
        self.steps = 0;
    }

    /// Runs one fixed step of `dt` seconds under `gravity`, mesh colliders
    /// read from `meshes`. Returns what the step began touching.
    pub fn step_once(
        &mut self,
        world: &mut World,
        meshes: &Meshes,
        gravity: Vec3,
        dt: f32,
    ) -> &[Contact3D] {
        self.step_on(world, meshes, gravity, dt, None)
    }

    /// [`PhysicsWorld3D::step_once`], its parallel phases spread over
    /// `jobs` — the engine's pool — when there is one, rather than over
    /// threads of the world's own.
    pub fn step_on(
        &mut self,
        world: &mut World,
        meshes: &Meshes,
        gravity: Vec3,
        dt: f32,
        jobs: Option<&JobPool>,
    ) -> &[Contact3D] {
        if !(dt > 0.0 && dt.is_finite()) {
            // No time passed: nothing began, ended or broke.
            self.events.clear();
            self.broken.clear();
            return &self.contacts;
        }
        let stepped = step(
            world,
            &mut self.state,
            meshes,
            &self.params,
            gravity,
            dt,
            jobs,
        );
        self.contacts = stepped.contacts;
        self.events = self.touching.update(stepped.touching);
        self.broken = stepped.broken;
        self.steps += 1;
        &self.contacts
    }
}
