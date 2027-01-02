//! A side world is never run: not ticked, stepped, its controls or its
//! ragdolls.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_ecs::World;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{
    Collider3D, Name, ParticleEmitter2D, Ragdoll3D, RagdollBone3D, RagdollPart3D, RigidBody3D,
    Sprite2D, Transform2D, Transform3D, UiButton, UiRect,
};

use super::helpers::{assets, loaded, named};
use crate::app::headless::Headless;
use crate::app::side_world::SideWorldSource;
use crate::app::App;

#[test]
fn a_side_world_is_never_ticked_stepped_or_its_controls_run() {
    let calls = Rc::new(Cell::new(0_u32));
    let seen = Rc::new(Cell::new(0_usize));
    let (counted, saw) = (calls.clone(), seen.clone());
    let app = App::default()
        .with_asset_root(assets())
        .with_update(move |tick| {
            counted.set(counted.get() + 1);
            saw.set(saw.get() + named(tick.world, "Side").len());
        });
    // A screen, so the controls lay out and run.
    let mut session = Headless::new(app).with_screen(Vec2::new(320.0, 180.0));
    // The same three things in both worlds: the app's show the systems ran.
    let magenta = [1.0, 0.0, 1.0, 1.0];
    let fill = |world: &mut World, prefix: &str| {
        let emitter = world.spawn();
        world.insert(emitter, Name(format!("{prefix} emitter")));
        world.insert(emitter, Transform2D::default());
        world.insert(emitter, ParticleEmitter2D::default());
        let button = world.spawn();
        world.insert(button, Name(format!("{prefix} button")));
        world.insert(button, UiRect::stretched(0.0));
        world.insert(button, UiButton::default());
        world.insert(button, Sprite2D::new(magenta));
        let body = world.spawn();
        world.insert(body, Name(format!("{prefix} body")));
        world.insert(body, Transform3D::default());
        world.insert(body, Collider3D::sphere(0.5));
        let mut moving = RigidBody3D::new_dynamic(1.0);
        moving.velocity = Vec3::new(3.0, 0.0, 0.0);
        world.insert(body, moving);
        // A ragdoll switched on, of one bone: its owner's own place.
        let figure = world.spawn();
        world.insert(figure, Name(format!("{prefix} figure")));
        world.insert(figure, Transform3D::default());
        world.insert(
            figure,
            Ragdoll3D {
                bones: vec![RagdollBone3D::default()],
                active: true,
                ..Ragdoll3D::default()
            },
        );
    };
    fill(session.world_mut(), "Mine");
    let file = loaded(&session, |side: &mut World| fill(side, "Side"));
    let side = session
        .open_side_world(&SideWorldSource::Loaded(file))
        .expect("a scene read opens");
    session.step(30, 1.0 / 60.0);
    let app = session.into_app();
    let side = &app.side_worlds.get(side).expect("open").world;

    assert_eq!(calls.get(), 30, "the game ticked each frame");
    assert_eq!(seen.get(), 0, "never with a side entity");
    let alive = |world: &World, name: &str| {
        let e = named(world, name)[0];
        world.get::<ParticleEmitter2D>(e).expect("kept").alive()
    };
    // The default emitter: twenty a second, each living 0.8 s or more, so
    // half a second of stepping leaves all ten it emitted.
    assert_eq!(alive(&app.world, "Mine emitter"), 10, "the app's emitted");
    assert_eq!(alive(side, "Side emitter"), 0, "no particle stepped");
    let face = |world: &World, name: &str| {
        let e = named(world, name)[0];
        world.get::<Sprite2D>(e).expect("kept").color
    };
    assert_ne!(face(&app.world, "Mine button"), magenta, "the app's ran");
    assert_eq!(face(side, "Side button"), magenta, "no control ran");
    let x = |world: &World, name: &str| {
        let e = named(world, name)[0];
        world.get::<Transform3D>(e).expect("kept").translation.x
    };
    assert!(x(&app.world, "Mine body") > 0.5, "the app's body moved");
    assert_eq!(x(side, "Side body"), 0.0, "no body stepped");
    let parts = |world: &World| world.component_count::<RagdollPart3D>();
    assert_eq!(parts(&app.world), 1, "the app's ragdoll fell");
    assert_eq!(parts(side), 0, "no ragdoll part spawned");
}
