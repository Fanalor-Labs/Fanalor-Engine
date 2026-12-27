//! A random game: a small world changed every way a game can change it,
//! asked every kind of question after each change.

use fanalor_assets::{BuiltinMesh, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    hierarchy, CharacterBody3D, Collider3D, ColliderShape3D, CollisionLayers, LagCompensated,
    Parent, RigidBody3D, SceneId, Sensor, Transform3D,
};

use crate::query3d::{self, gather, gather_body, QueryFilter};
use crate::rewind::{PoseHistory3D, Rewound3D};
use crate::{move_and_slide, refresh_contact, PhysicsWorld3D};
use fanalor_scene::particles::rng::Rng;

const DT: f32 = 1.0 / 60.0;
/// Half the side of the square everything is put in, in metres.
const ROOM: f32 = 12.0;
const TICKS: u32 = 24;

/// What the game is, and what it answered.
struct Game {
    rng: Rng,
    world: World,
    physics: PhysicsWorld3D,
    meshes: Meshes,
    history: PoseHistory3D,
    /// Every entity ever spawned, the dead too: a stale handle is asked
    /// about and written to as a live one is.
    entities: Vec<Entity>,
    walkers: Vec<Entity>,
    answers: Vec<String>,
}

/// Plays the game `seed` makes and answers everything every query found.
pub(super) fn play(seed: u64) -> Vec<String> {
    let mut game = Game {
        rng: Rng::new(seed),
        world: World::new(),
        physics: PhysicsWorld3D::new(),
        meshes: Meshes::new(),
        history: PoseHistory3D::new(8),
        entities: Vec::new(),
        walkers: Vec::new(),
        answers: Vec::new(),
    };
    game.set_up();
    for tick in 1..=TICKS {
        for _ in 0..game.below(5) {
            game.change();
            game.ask();
        }
        for walker in game.walkers.clone() {
            game.walk(walker);
        }
        // Not every tick: a world that only holds still colliders is not
        // stepped at all.
        if game.below(3) > 0 {
            let gravity = Vec3::new(0.0, -9.81, 0.0);
            game.physics
                .step_once(&mut game.world, &game.meshes, gravity, DT);
        }
        game.history.record(&game.world, tick);
        game.ask();
    }
    game.answers
}

impl Game {
    fn below(&mut self, count: usize) -> usize {
        (self.rng.between(0.0, count as f32) as usize).min(count - 1)
    }

    fn within(&mut self, half: f32) -> f32 {
        self.rng.between(-half, half)
    }

    fn place(&mut self) -> Vec3 {
        Vec3::new(self.within(ROOM), self.within(2.0) + 1.0, self.within(ROOM))
    }

    fn turn(&mut self) -> Quat {
        Quat::from_rotation_y(self.within(3.0)) * Quat::from_rotation_x(self.within(0.5))
    }

    /// Any entity, alive or not.
    fn any(&mut self) -> Entity {
        let nth = self.below(self.entities.len());
        self.entities[nth]
    }

    fn shape(&mut self) -> Collider3D {
        let size = 0.6 + self.within(0.4);
        let shape = match self.below(7) {
            0 => ColliderShape3D::Sphere { radius: size },
            1 => ColliderShape3D::Capsule {
                half_height: size * 2.0,
                radius: size * 0.5,
            },
            2 => ColliderShape3D::Cylinder {
                half_height: size,
                radius: size,
            },
            3 => ColliderShape3D::ConvexHull {
                points: vec![
                    Vec3::ZERO,
                    Vec3::X * size,
                    Vec3::Y * size,
                    Vec3::new(0.1, 0.2, size),
                ],
            },
            // What only a step can build.
            4 => ColliderShape3D::Mesh {
                mesh: MeshPath::Builtin(BuiltinMesh::Cube),
                convex: self.below(2) == 0,
            },
            _ => ColliderShape3D::Box {
                half_extents: Vec3::new(size, 0.5, size * 1.5),
            },
        };
        Collider3D::new(shape).with_offset(Vec3::Y * self.within(0.3))
    }

    /// An entity somewhere, a collider on it more often than not.
    fn spawn(&mut self) -> Entity {
        let entity = self.world.spawn();
        self.entities.push(entity);
        self.world.insert(entity, SceneId::new());
        if self.below(8) > 0 {
            let at = Transform3D::from_translation(self.place()).with_rotation(self.turn());
            self.world.insert(entity, at);
        }
        if self.below(6) > 0 {
            let shape = self.shape();
            self.world.insert(entity, shape);
        }
        if self.below(5) == 0 {
            self.world.insert(entity, LagCompensated);
        }
        entity
    }

    fn set_up(&mut self) {
        let floor = self.spawn();
        let at = Transform3D::from_translation(Vec3::NEG_Y);
        self.world.insert(floor, at);
        let slab = Collider3D::cuboid(Vec3::new(ROOM * 2.0, 0.5, ROOM * 2.0));
        self.world.insert(floor, slab);
        for _ in 0..40 {
            let entity = self.spawn();
            match self.below(4) {
                0 => {
                    self.world.insert(entity, RigidBody3D::new_dynamic(2.0));
                }
                1 => self.hang(entity),
                _ => {}
            }
        }
        for _ in 0..3 {
            let walker = self.spawn();
            let at = Transform3D::from_translation(self.place());
            self.world.insert(walker, at);
            let capsule = ColliderShape3D::Capsule {
                half_height: 0.9,
                radius: 0.3,
            };
            self.world.insert(walker, Collider3D::new(capsule));
            let body = CharacterBody3D {
                push_force: 50.0,
                ..Default::default()
            };
            self.world.insert(walker, body);
            self.walkers.push(walker);
        }
    }

    /// Hangs `entity` under another, when a hierarchy may.
    fn hang(&mut self, entity: Entity) {
        let parent = self.any();
        if self.world.is_alive(entity) && self.world.is_alive(parent) {
            let _ = hierarchy::set_parent(&mut self.world, entity, parent);
        }
    }

    /// One thing a game does to its world between two queries.
    fn change(&mut self) {
        let entity = self.any();
        // The floor and the walkers stay, or little would happen.
        let staying = entity == self.entities[0] || self.walkers.contains(&entity);
        let by = Vec3::new(self.within(3.0), self.within(0.5), self.within(3.0));
        match self.below(20) {
            0 | 1 => {
                self.spawn();
            }
            2 if !staying => {
                self.world.despawn(entity);
            }
            3 if !staying && self.world.is_alive(entity) => {
                hierarchy::despawn_recursive(&mut self.world, entity);
            }
            4..=7 => {
                if let Some(at) = self.world.get_mut::<Transform3D>(entity) {
                    at.translation += by;
                }
            }
            8 => {
                let turn = self.turn();
                if let Some(at) = self.world.get_mut::<Transform3D>(entity) {
                    at.rotation = turn;
                    at.scale = Vec3::splat(1.0 + by.x.abs());
                }
            }
            9 | 10 => self.hang(entity),
            11 => {
                hierarchy::clear_parent(&mut self.world, entity);
            }
            12 if !staying => {
                let shape = self.shape();
                self.world.insert(entity, shape);
            }
            13 if !staying => {
                if let Some(collider) = self.world.get_mut::<Collider3D>(entity) {
                    collider.offset += by;
                }
            }
            14 if !staying => {
                self.world.remove::<Collider3D>(entity);
            }
            15 => {
                let layers = 1 << self.below(3);
                self.world
                    .insert(entity, CollisionLayers::new(layers, CollisionLayers::ALL));
            }
            16 if !staying => {
                if self.world.remove::<Sensor>(entity).is_none() {
                    self.world.insert(entity, Sensor);
                }
            }
            17 if !staying => {
                if self.world.remove::<RigidBody3D>(entity).is_none() {
                    self.world.insert(entity, RigidBody3D::new_dynamic(1.0));
                }
            }
            18 => {
                // Out of the world and back, or gone and back.
                let lost = [Vec3::NAN, Vec3::splat(2.0e6)][self.below(2)];
                if let Some(at) = self.world.get::<Transform3D>(entity).copied() {
                    self.world
                        .insert(entity, Transform3D::from_translation(lost));
                    self.ask();
                    if self.below(4) > 0 {
                        self.world.insert(entity, at);
                    } else {
                        self.world.remove::<Transform3D>(entity);
                    }
                }
            }
            _ => {
                for (nth, (_, at)) in self.world.query_mut::<Transform3D>().enumerate() {
                    if nth % 3 == 1 {
                        at.translation += by * 0.2;
                    }
                }
            }
        }
        // A file can name what `set_parent` refuses: a loop.
        if self.below(40) == 0 {
            let (a, b) = (self.any(), self.any());
            for (child, parent) in [(a, b), (b, a)] {
                let id = SceneId::new();
                self.world.insert(child, Parent::resolved(id, parent));
            }
        }
    }

    fn walk(&mut self, walker: Entity) {
        let velocity = Vec3::new(self.within(6.0), -1.0, self.within(6.0));
        let slide = move_and_slide(&mut self.world, &self.physics, walker, velocity, DT);
        self.answer("move", &slide);
        let at = self.world.get::<Transform3D>(walker).copied();
        self.answer("at", &at);
        if self.below(4) == 0 {
            let contact = refresh_contact(&mut self.world, &self.physics, walker);
            self.answer("contact", &contact);
        }
    }

    /// Asks every kind of question once, now and of the past.
    fn ask(&mut self) {
        let mut filter = QueryFilter::new();
        if self.below(3) == 0 {
            filter = filter.looking_at(1 << self.below(3));
        }
        if self.below(3) == 0 {
            filter = filter.with_sensors();
        }
        if self.below(3) == 0 {
            let out = self.any();
            filter = filter.excluding(out);
        }
        let from = self.place() + Vec3::Y * 2.0;
        let way = [
            Vec3::NEG_Y,
            Vec3::new(self.within(1.0), 0.0, self.within(1.0)),
        ][self.below(2)];
        let long = [3.0, 30.0, f32::INFINITY][self.below(3)];
        let at = Transform3D::from_translation(self.place()).with_rotation(self.turn());
        let ball = ColliderShape3D::Sphere {
            radius: 1.0 + self.within(0.8),
        };
        let motion = Vec3::new(self.within(5.0), self.within(2.0), self.within(5.0));
        let body = self.any();
        let tick = f64::from(self.rng.between(0.0, TICKS as f32));
        let (world, physics) = (&self.world, &self.physics);

        let mut found = Vec::new();
        let around = parry3d::bounding_volume::Aabb::new(from - Vec3::splat(3.0), from + Vec3::ONE);
        for placed in gather(world, physics.shapes(), &filter, &around)
            .iter()
            .chain(&gather_body(world, physics.shapes(), body))
        {
            found.push(format!(
                "{:?}",
                (
                    (placed.entity, placed.owner, placed.pose, placed.frame),
                    (placed.local, placed.aabb, placed.dynamic, placed.sensor),
                    (placed.layers, placed.material, placed.shape.shape_type()),
                )
            ));
        }
        found.push(format!(
            "{:?}",
            query3d::ray_from_outside(world, physics, from, way, long, filter)
        ));
        found.push(format!("{:?}", query3d::mass(world, physics, body)));
        for rewound in [
            Rewound3D::live(world, physics),
            self.history.rewound(world, physics, tick),
        ] {
            found.push(format!("{:?}", rewound.ray(from, way, long, filter)));
            found.push(format!(
                "{:?}",
                rewound.shape_cast(&ball, &at, motion, filter)
            ));
            found.push(format!("{:?}", rewound.overlap(&ball, &at, filter)));
        }
        self.answers.extend(found);
    }

    fn answer(&mut self, what: &str, answer: &dyn std::fmt::Debug) {
        self.answers.push(format!("{what} {answer:?}"));
    }
}
