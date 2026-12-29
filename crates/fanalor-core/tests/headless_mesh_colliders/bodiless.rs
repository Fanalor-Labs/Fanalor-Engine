//! A mesh floor in a world with no 3D body, where no 3D step ever runs:
//! as solid as in one that has them (decision d172).

use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath, ModelColliders};
use fanalor_core::physics3d::move_and_slide;
use fanalor_core::{query3d, App, Headless, QueryFilter, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::format::{save, ComponentRegistry};
use fanalor_scene::{
    CharacterBody3D, Collider3D, ColliderShape3D, Persistent, RigidBody3D, SceneId, Transform3D,
};
use fanalor_testkit::scratch_root;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::alone;
use crate::models::{floor_gltf, place_model, FRAME};

/// The height of the ground under the origin, as each fixed tick asked.
type Ground = Rc<RefCell<Vec<Option<f32>>>>;

/// The height of what a ray down from ten metres up meets.
fn ground(tick: &Tick<'_>) -> Option<f32> {
    let from = Vec3::new(0.0, 10.0, 0.0);
    let (world, physics) = (&*tick.world, tick.physics_3d);
    let mask = QueryFilter::new().looking_at(1);
    query3d::ray(world, physics, from, Vec3::NEG_Y, 90.0, mask).map(|hit| 10.0 - hit.distance)
}

/// An app under `root` whose fixed tick asks for the ground, falls every
/// character onto it, and does `also`.
fn app(root: &Path, mut also: impl FnMut(&mut Tick<'_>, u32) + 'static) -> (App, Ground) {
    let asked = Ground::default();
    let answers = asked.clone();
    let mut nth = 0;
    let mut app = App::default()
        .with_asset_root(root)
        .with_fixed_update(move |tick| {
            nth += 1;
            answers.borrow_mut().push(ground(tick));
            let walkers: Vec<Entity> = tick.world.query::<CharacterBody3D>().map(|w| w.0).collect();
            for walker in walkers {
                let fall = Vec3::NEG_Y * 3.0;
                move_and_slide(tick.world, tick.physics_3d, walker, fall, tick.delta);
            }
            also(tick, nth);
        });
    app.gravity_3d = Vec3::NEG_Y * 9.81;
    (app, asked)
}

/// The floor's model at `path`, its top at `top`, placed in `app`.
fn floor(app: &mut App, root: &Path, path: &str, top: f32) -> Entity {
    let (gltf, at) = (floor_gltf(top), Transform3D::default());
    place_model(app, root, path, &gltf, ModelColliders::Mesh, at)
}

/// A character two metres tall on a layer the ground's ray passes by,
/// `height` metres up, there through a scene change.
fn walker(app: &mut App, height: f32) -> Entity {
    let walker = app.world.spawn();
    app.world.insert(walker, SceneId::new());
    let at = Transform3D::from_translation(Vec3::Y * (height + 1.0));
    app.world.insert(walker, at);
    let capsule = ColliderShape3D::Capsule {
        half_height: 1.0,
        radius: 0.3,
    };
    app.world.insert(walker, Collider3D::new(capsule));
    let layers = fanalor_scene::CollisionLayers::new(0b10, 0b01);
    app.world.insert(walker, layers);
    app.world.insert(walker, CharacterBody3D::default());
    app.world.insert(walker, Persistent);
    walker
}

fn feet(session: &Headless, walker: Entity) -> f32 {
    let at = session.world().get::<Transform3D>(walker);
    at.expect("a transform").translation.y - 1.0
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).expect("valid")
}

/// Writes a scene of one mesh floor at `file`, its top at `top`.
fn floor_scene(root: &Path, file: &str, model: &str, top: f32) {
    let mut app = App::default();
    floor(&mut app, root, model, top);
    let registry = ComponentRegistry::with_defaults();
    save(&app.world, &registry, &root.join(file)).expect("written");
}

#[test]
fn a_character_stands_on_a_mesh_and_a_ray_finds_it_from_the_first_tick() {
    let root = scratch_root();
    let (mut app, asked) = app(root.path(), |_, _| {});
    floor(&mut app, root.path(), "models/floor.gltf", 0.0);
    let walker = walker(&mut app, 0.0);
    let mut session = Headless::new(app);
    session.step(60, FRAME);
    assert_eq!(*asked.borrow(), vec![Some(0.0); 60]);
    assert!(
        feet(&session, walker).abs() < 0.05,
        "{}",
        feet(&session, walker)
    );
    assert_eq!(session.physics_3d().steps(), 0, "nothing to step");
}

#[test]
fn a_mesh_stays_solid_when_the_last_body_goes() {
    let root = scratch_root();
    let (mut app, asked) = app(root.path(), |tick, nth| {
        if nth == 10 {
            let balls: Vec<Entity> = tick.world.query::<RigidBody3D>().map(|b| b.0).collect();
            balls
                .into_iter()
                .for_each(|ball| _ = tick.world.despawn(ball));
        }
    });
    let scaled = floor(&mut app, root.path(), "models/floor.gltf", 0.0);
    let ball = app.world.spawn();
    app.world
        .insert(ball, Transform3D::from_translation(Vec3::X * 50.0));
    app.world.insert(ball, Collider3D::sphere(0.5));
    app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
    let walker = walker(&mut app, 0.0);
    let mut session = Headless::new(app);
    session.step(30, FRAME);
    // Another shape than the last step built, and no step to build it.
    let at = session.world_mut().get_mut::<Transform3D>(scaled);
    at.expect("a transform").scale = Vec3::splat(2.0);
    session.step(30, FRAME);
    assert_eq!(*asked.borrow(), vec![Some(0.0); 60]);
    assert!(
        feet(&session, walker).abs() < 0.05,
        "{}",
        feet(&session, walker)
    );
}

#[test]
fn a_mesh_saved_again_moved_or_despawned_is_met_as_it_is() {
    let root = scratch_root();
    let (mut app, asked) = app(root.path(), |_, _| {});
    let floor = floor(&mut app, root.path(), "models/low.gltf", 0.0);
    let walker = walker(&mut app, 0.0);
    let mut session = Headless::new(app);
    let last = || asked.borrow().last().copied().expect("asked");
    session.step(5, FRAME);
    std::fs::write(root.join("models/low.gltf"), floor_gltf(-1.0)).expect("written");
    session.reload(&path("models/low.gltf"));
    session.step(1, FRAME);
    assert_eq!(last(), Some(-1.0), "the file's new triangles");
    session.step(60, FRAME);
    assert!((feet(&session, walker) + 1.0).abs() < 0.05);

    let at = session.world_mut().get_mut::<Transform3D>(floor);
    at.expect("a transform").translation.y = -1.0;
    session.step(1, FRAME);
    assert_eq!(last(), Some(-2.0), "moved");
    fanalor_scene::hierarchy::despawn_recursive(session.world_mut(), floor);
    session.step(1, FRAME);
    assert_eq!(last(), None, "gone");
}

#[test]
fn a_change_of_scene_and_one_loaded_beside_bring_their_own_mesh() {
    let root = scratch_root();
    floor_scene(root.path(), "low.ron", "models/a.gltf", -1.0);
    floor_scene(root.path(), "high.ron", "models/b.gltf", 0.5);
    let load = Rc::new(RefCell::new(None));
    let (mut app, asked) = app(root.path(), move |tick, nth| match nth {
        5 => tick.load_scene(&path("low.ron")),
        10 => *load.borrow_mut() = Some(tick.add_scene(&path("high.ron"))),
        15 => tick.unload_scene(load.borrow_mut().take().expect("added")),
        _ => {}
    });
    floor(&mut app, root.path(), "models/first.gltf", 0.0);
    let mut session = Headless::new(app);
    session.step(20, FRAME);
    let mut expected = vec![Some(0.0); 5];
    expected.extend([Some(-1.0); 5]);
    expected.extend([Some(0.5); 5]);
    expected.extend([Some(-1.0); 5]);
    assert_eq!(*asked.borrow(), expected);
}

#[test]
fn a_mesh_put_in_by_a_tick_is_solid_in_the_next() {
    let _alone = alone();
    let root = scratch_root();
    let mut other = App::default();
    floor(&mut other, root.path(), "models/late.gltf", 0.0);
    let shape = other
        .world
        .query::<Collider3D>()
        .next()
        .expect("one")
        .1
        .clone();
    let (app, asked) = app(root.path(), move |tick, nth| {
        if nth == 3 {
            let late = tick.world.spawn();
            tick.world.insert(late, Transform3D::default());
            tick.world.insert(late, shape.clone());
            // Asked for before its model can have been read.
            assert_eq!(ground(tick), None);
        }
    });
    fanalor_core::logging::init(false);
    let mut session = Headless::new(app);
    session.take_logs();
    // Two ticks a frame: the next is in the same one.
    session.step(3, 2.0 * FRAME);
    assert_eq!(asked.borrow()[..4], [None, None, None, Some(0.0)]);
    assert_eq!(refusals(&mut session), Vec::<String>::new());
}

/// The lines logged since that say a collider does not collide.
fn refusals(session: &mut Headless) -> Vec<String> {
    let lines = session.take_logs().into_iter().map(|line| line.message);
    lines
        .filter(|line| line.contains("does not collide"))
        .collect()
}

#[test]
fn a_mesh_that_cannot_be_built_is_said_once() {
    let _alone = alone();
    fanalor_core::logging::init(false);
    let root = scratch_root();
    let (mut app, asked) = app(root.path(), |_, _| {});
    let lost = |world: &mut World, name: &str| {
        let entity = world.spawn();
        world.insert(entity, Transform3D::default());
        let mesh = fanalor_assets::MeshPath::File(path(name));
        let shape = ColliderShape3D::Mesh {
            mesh,
            convex: false,
        };
        world.insert(entity, Collider3D::new(shape));
    };
    // Two of one mesh: one line, for a level is hundreds over a few.
    lost(&mut app.world, "models/lost_once.gltf#Mesh0/Primitive0");
    lost(&mut app.world, "models/lost_once.gltf#Mesh0/Primitive0");
    let mut session = Headless::new(app);
    session.take_logs();
    session.step(30, FRAME);
    assert_eq!(asked.borrow().last(), Some(&None));
    let said = refusals(&mut session);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("lost_once"), "{said:?}");
}

/// Whose scale changes every tick.
struct Pulse;

#[test]
fn a_mesh_that_cannot_be_built_is_said_once_however_its_scale_changes() {
    let _alone = alone();
    fanalor_core::logging::init(false);
    for body in [false, true] {
        let root = scratch_root();
        let flat = |convex| {
            Collider3D::new(ColliderShape3D::Mesh {
                mesh: MeshPath::Builtin(BuiltinMesh::Plane),
                convex,
            })
        };
        let (mut app, _) = app(root.path(), move |tick, nth| {
            let (entity, _) = tick.world.query::<Pulse>().next().expect("one");
            let scale = 1.0 + (nth % 7) as f32;
            tick.world
                .get_mut::<Transform3D>(entity)
                .expect("one")
                .scale = Vec3::splat(scale);
            // Mended, and broken again: news.
            if nth == 40 || nth == 60 {
                tick.world.insert(entity, flat(nth == 60));
            }
        });
        let entity = app.world.spawn();
        app.world.insert(entity, Pulse);
        app.world.insert(entity, Transform3D::default());
        // A plane has no hull.
        app.world.insert(entity, flat(true));
        if body {
            let ball = app.world.spawn();
            app.world
                .insert(ball, Transform3D::from_translation(Vec3::Y * 30.0));
            app.world.insert(ball, Collider3D::sphere(0.5));
            app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
        }
        let mut session = Headless::new(app);
        session.take_logs();
        session.step(30, FRAME);
        let said = refusals(&mut session);
        assert_eq!(said.len(), 1, "with a body: {body}: {said:?}");
        session.step(60, FRAME);
        let said = refusals(&mut session);
        assert_eq!(said.len(), 1, "with a body: {body}: {said:?}");
    }
}
