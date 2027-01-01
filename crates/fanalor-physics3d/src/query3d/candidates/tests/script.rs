//! A random game: a small world changed every way a game can change it,
//! asked every kind of question after each change.

use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    hierarchy, CharacterBody3D, Collider3D, ColliderShape3D, CollisionLayers, LagCompensated,
    Parent, RigidBody3D, SceneId, Sensor, Transform3D,
};

use crate::query3d::{self, gather, gather_body, QueryFilter};
use crate::rewind::{compensated, PoseHistory3D, Rewound3D};
use crate::{move_and_slide, refresh_contact, PhysicsWorld3D};
use fanalor_scene::particles::rng::Rng;

const DT: f32 = 1.0 / 60.0;
/// Half the side of the square everything is put in, in metres.
const ROOM: f32 = 12.0;
const TICKS: u32 = 24;

/// The mesh a hot reload replaces.
const MODEL: &str = "models/rock.glb#mesh0";

/// One of the game's two worlds.
#[derive(Default)]
struct Level {
    world: World,
    /// Every entity ever spawned, the dead too: a stale handle is asked
    /// about and written to as a live one is.
    entities: Vec<Entity>,
    walkers: Vec<Entity>,
}

/// What the game is, and what it answered.
struct Game {
    rng: Rng,
    level: Level,
    physics: PhysicsWorld3D,
    /// The world and the physics it is not playing in now, taken up apart
    /// from each other.
    other_level: Level,
    other_physics: PhysicsWorld3D,
    meshes: Meshes,
    history: PoseHistory3D,
    answers: Vec<String>,
}

/// Plays the game `seed` makes and answers everything every query found.
pub(super) fn play(seed: u64) -> Vec<String> {
    let mut game = Game {
        rng: Rng::new(seed),
        level: Level::default(),
        physics: PhysicsWorld3D::new(),
        other_level: Level::default(),
        other_physics: PhysicsWorld3D::new(),
        meshes: Meshes::new(),
        history: PoseHistory3D::new(8),
        answers: Vec::new(),
    };
    game.reload();
    game.set_up();
    std::mem::swap(&mut game.level, &mut game.other_level);
    game.set_up();
    for tick in 1..=TICKS {
        for _ in 0..game.below(5) {
            game.change();
            game.ask();
        }
        for walker in game.level.walkers.clone() {
            game.walk(walker);
        }
        // As the app does before each tick, and now and then not.
        if game.below(4) > 0 {
            game.physics.read_meshes(&game.meshes);
        }
        // Not every tick: a world that only holds still colliders is not
        // stepped at all.
        if game.below(3) > 0 {
            let gravity = Vec3::new(0.0, -9.81, 0.0);
            game.physics
                .step_once(&mut game.level.world, &game.meshes, gravity, DT);
        }
        game.history.record(&game.level.world, tick);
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
        let nth = self.below(self.level.entities.len());
        self.level.entities[nth]
    }

    fn shape(&mut self) -> Collider3D {
        let size = 0.6 + self.within(0.4);
        let shape = match self.below(8) {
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
            // What is built from the store, and one that is reloaded.
            5 => ColliderShape3D::Mesh {
                mesh: MeshPath::File(AssetPath::new(MODEL).expect("a path")),
                convex: self.below(2) == 0,
            },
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
        let entity = self.level.world.spawn();
        self.level.entities.push(entity);
        self.level.world.insert(entity, SceneId::new());
        if self.below(8) > 0 {
            let at = Transform3D::from_translation(self.place()).with_rotation(self.turn());
            self.level.world.insert(entity, at);
        }
        if self.below(6) > 0 {
            let shape = self.shape();
            self.level.world.insert(entity, shape);
        }
        if self.below(5) == 0 {
            self.level.world.insert(entity, LagCompensated);
        }
        entity
    }

    fn set_up(&mut self) {
        let floor = self.spawn();
        let at = Transform3D::from_translation(Vec3::NEG_Y);
        self.level.world.insert(floor, at);
        let slab = Collider3D::cuboid(Vec3::new(ROOM * 2.0, 0.5, ROOM * 2.0));
        self.level.world.insert(floor, slab);
        for _ in 0..50 {
            let entity = self.spawn();
            match self.below(4) {
                0 => {
                    self.level
                        .world
                        .insert(entity, RigidBody3D::new_dynamic(2.0));
                }
                1 => self.hang(entity),
                _ => {}
            }
        }
        for _ in 0..3 {
            let walker = self.spawn();
            let at = Transform3D::from_translation(self.place());
            self.level.world.insert(walker, at);
            let capsule = ColliderShape3D::Capsule {
                half_height: 0.9,
                radius: 0.3,
            };
            self.level.world.insert(walker, Collider3D::new(capsule));
            let body = CharacterBody3D {
                push_force: 50.0,
                ..Default::default()
            };
            self.level.world.insert(walker, body);
            self.level.walkers.push(walker);
        }
    }

    /// Stores the model's mesh with other triangles than it had.
    fn reload(&mut self) {
        let cube = MeshPath::Builtin(BuiltinMesh::Cube);
        let mut data = self.meshes.data_of(&cube).expect("a built-in").clone();
        let size = [0.5, 1.0, 3.0][self.below(3)];
        for vertex in &mut data.vertices {
            vertex.position = vertex.position.map(|at| at * size);
        }
        let path = AssetPath::new(MODEL).expect("a path");
        self.meshes.insert_file(&path, data).expect("a cube");
    }

    /// Something the size of the whole game: another world or physics
    /// taken up, a mesh reloaded, everything written in one pass.
    fn upheaval(&mut self) {
        let by = Vec3::new(self.within(1.5), 0.0, self.within(1.5));
        let every = [1, 1, 3][self.below(3)];
        match self.below(11) {
            0 | 1 => std::mem::swap(&mut self.level, &mut self.other_level),
            2 | 3 => std::mem::swap(&mut self.physics, &mut self.other_physics),
            4 => {
                self.level.world.clear();
                self.level.entities.clear();
                self.level.walkers.clear();
                self.ask_of_nothing();
                self.set_up();
            }
            5 => self.reload(),
            6 => {
                let path = AssetPath::new(MODEL).expect("a path");
                self.meshes.remove_file(&path);
            }
            7 => {
                let colliders = self.level.world.query_mut::<Collider3D>();
                for (nth, (_, collider)) in colliders.enumerate() {
                    if nth % 5 == every {
                        collider.offset += by * 0.2;
                    }
                }
            }
            8 => {
                let parents = self.level.world.query_mut::<Parent>();
                for (nth, (_, link)) in parents.enumerate() {
                    if nth % 5 == every {
                        link.entity = None;
                    }
                }
            }
            _ => {
                let transforms = self.level.world.query_mut::<Transform3D>();
                for (nth, (_, at)) in transforms.enumerate() {
                    if nth % every == 0 {
                        at.translation += by;
                    }
                }
            }
        }
    }

    /// A query of a world with nothing in it.
    fn ask_of_nothing(&mut self) {
        let (world, physics) = (&self.level.world, &self.physics);
        let found = query3d::ray(
            world,
            physics,
            Vec3::Y * 5.0,
            Vec3::NEG_Y,
            90.0,
            QueryFilter::new(),
        );
        self.answer("nothing", &found);
    }

    /// Hangs `entity` under another, when a hierarchy may.
    fn hang(&mut self, entity: Entity) {
        let parent = self.any();
        if self.level.world.is_alive(entity) && self.level.world.is_alive(parent) {
            let _ = hierarchy::set_parent(&mut self.level.world, entity, parent);
        }
    }

    /// One thing a game does to its world between two queries.
    fn change(&mut self) {
        let entity = self.any();
        // The floor and the walkers stay, or little would happen.
        let staying = entity == self.level.entities[0] || self.level.walkers.contains(&entity);
        let by = Vec3::new(self.within(3.0), self.within(0.5), self.within(3.0));
        if self.below(5) == 0 {
            self.upheaval();
            return;
        }
        match self.below(21) {
            0 | 1 => {
                self.spawn();
            }
            2 if !staying => {
                self.level.world.despawn(entity);
            }
            3 if !staying && self.level.world.is_alive(entity) => {
                hierarchy::despawn_recursive(&mut self.level.world, entity);
            }
            4..=7 => {
                if let Some(at) = self.level.world.get_mut::<Transform3D>(entity) {
                    at.translation += by;
                }
            }
            8 => {
                let (turn, nth) = (self.turn(), self.below(6));
                if let Some(at) = self.level.world.get_mut::<Transform3D>(entity) {
                    at.rotation = turn;
                    // Mirrored and flat as well: a flat one has no shape.
                    let scales = [Vec3::splat(1.0 + by.x.abs()), Vec3::new(-1.0, 1.0, 2.0)];
                    let flat = [Vec3::NEG_ONE, Vec3::ZERO, Vec3::new(1.0, 0.0, 1.0)];
                    at.scale = [scales[0], scales[0], scales[1], flat[0], flat[1], flat[2]][nth];
                }
            }
            9 | 10 => self.hang(entity),
            11 => {
                hierarchy::clear_parent(&mut self.level.world, entity);
            }
            12 if !staying => {
                let shape = self.shape();
                self.level.world.insert(entity, shape);
            }
            13 if !staying => {
                if let Some(collider) = self.level.world.get_mut::<Collider3D>(entity) {
                    collider.offset += by;
                }
            }
            14 if !staying => {
                self.level.world.remove::<Collider3D>(entity);
            }
            15 => {
                let layers = 1 << self.below(3);
                self.level
                    .world
                    .insert(entity, CollisionLayers::new(layers, CollisionLayers::ALL));
            }
            16 if !staying => {
                if self.level.world.remove::<Sensor>(entity).is_none() {
                    self.level.world.insert(entity, Sensor);
                }
            }
            17 if !staying => {
                if self.level.world.remove::<RigidBody3D>(entity).is_none() {
                    self.level
                        .world
                        .insert(entity, RigidBody3D::new_dynamic(1.0));
                }
            }
            18 => {
                // Out of the world and back, or gone and back.
                let lost = [Vec3::NAN, Vec3::splat(2.0e6)][self.below(2)];
                if let Some(at) = self.level.world.get::<Transform3D>(entity).copied() {
                    self.level
                        .world
                        .insert(entity, Transform3D::from_translation(lost));
                    self.ask();
                    if self.below(4) > 0 {
                        self.level.world.insert(entity, at);
                    } else {
                        self.level.world.remove::<Transform3D>(entity);
                    }
                }
            }
            // On the grid, where bounds meet a question's face to face.
            _ if !staying => {
                let at = Transform3D::from_translation(self.place().round());
                self.level.world.insert(entity, at);
                let cube = Collider3D::cuboid(Vec3::ONE);
                self.level.world.insert(entity, cube);
            }
            _ => {}
        }
        // A file can name what `set_parent` refuses: a loop.
        if self.below(40) == 0 {
            let (a, b) = (self.any(), self.any());
            for (child, parent) in [(a, b), (b, a)] {
                let id = SceneId::new();
                self.level.world.insert(child, Parent::resolved(id, parent));
            }
        }
    }

    fn walk(&mut self, walker: Entity) {
        let velocity = Vec3::new(self.within(6.0), -1.0, self.within(6.0));
        let slide = move_and_slide(&mut self.level.world, &self.physics, walker, velocity, DT);
        self.answer("move", &slide);
        let at = self.level.world.get::<Transform3D>(walker).copied();
        self.answer("at", &at);
        if self.below(4) == 0 {
            let contact = refresh_contact(&mut self.level.world, &self.physics, walker);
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
        let mut from = self.place() + Vec3::Y * 2.0;
        let way = [
            Vec3::NEG_Y,
            Vec3::new(self.within(1.0), 0.0, self.within(1.0)),
        ][self.below(2)];
        let long = [3.0, 30.0, f32::INFINITY][self.below(3)];
        let mut at = Transform3D::from_translation(self.place()).with_rotation(self.turn());
        let mut ball = ColliderShape3D::Sphere {
            radius: 1.0 + self.within(0.8),
        };
        if self.below(3) == 0 {
            from = from.round();
            at = Transform3D::from_translation(at.translation.round());
            ball = ColliderShape3D::Box {
                half_extents: Vec3::ONE,
            };
        }
        let motion = Vec3::new(self.within(5.0), self.within(2.0), self.within(5.0));
        let body = self.any();
        let tick = f64::from(self.rng.between(0.0, TICKS as f32));
        let (world, physics) = (&self.level.world, &self.physics);

        // Found down from the marks, by links kept since the last look: the
        // same as asked of each collider up, whatever the game did.
        let marked: std::collections::BTreeSet<Entity> = world
            .query::<Collider3D>()
            .map(|(entity, _)| entity)
            .filter(|&entity| compensated(world, entity))
            .collect();
        let past = self.history.rewound(world, physics, 0.0);
        if past.tick().is_some() {
            assert_eq!(
                past.compensated()
                    .collect::<std::collections::BTreeSet<_>>(),
                marked
            );
        }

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
