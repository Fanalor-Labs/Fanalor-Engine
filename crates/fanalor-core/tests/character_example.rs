//! The `character` example, played headless: walking it into its crate
//! pushes the crate and keeps it on the floor, its collider one size, while
//! the clips squash and stretch its look (stage 162 — the clips scaled the
//! body, so its collider grew into the crate, lost the floor and replayed
//! the landing squash every few steps of a push).

use std::path::Path;

use fanalor_core::{App, Headless, WindowConfig};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{CharacterBody2D, Collider2D, Name, RigidBody2D, Transform2D};

#[path = "../examples/character.rs"]
// The example's `main` goes unused: the test drives only its `game`.
#[allow(dead_code)]
mod example;

const FRAME: f32 = 1.0 / 60.0;

fn at(session: &Headless, entity: Entity) -> Vec2 {
    session
        .world()
        .get::<Transform2D>(entity)
        .expect("placed")
        .translation
}

#[test]
fn pushing_the_crate_keeps_the_floor_and_the_look_squashes() {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
    let (app, me) = example::game(app);
    let mut session = Headless::new(app);
    let crate_ = session
        .world()
        .query::<RigidBody2D>()
        .map(|(entity, _)| entity)
        .next()
        .expect("the crate");
    let look = session
        .world()
        .query::<Name>()
        .find(|(_, name)| name.as_str() == "Look")
        .map(|(entity, _)| entity)
        .expect("the look");
    let collider = *session.world().get::<Collider2D>(me).expect("a collider");
    session.step(60, FRAME);
    let from = at(&session, crate_);

    session.press("move_left");
    let mut scales = Vec::new();
    for frame in 0..180 {
        session.step(1, FRAME);
        let body = session.world().get::<CharacterBody2D>(me).expect("a body");
        let stands = at(&session, me);
        assert!(
            body.is_on_floor() && (stands.y - 0.3).abs() < 0.02,
            "frame {frame}: on the floor {}, at {stands}",
            body.is_on_floor()
        );
        assert_eq!(session.world().get::<Collider2D>(me), Some(&collider));
        assert_eq!(
            session.world().get::<Transform2D>(me).map(|t| t.scale),
            Some(Vec2::ONE),
            "the body is never scaled"
        );
        let look = session.world().get::<Transform2D>(look).expect("placed");
        scales.push(look.scale.y);
    }
    let to = at(&session, crate_);
    assert!(to.x < from.x - 0.3, "pushed: {from} to {to}");
    let (low, high) = scales
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &s| (lo.min(s), hi.max(s)));
    assert!(high - low > 0.01, "the look bobs: {low}..{high}");
}
