//! A rope holding its length, and going slack.

use super::*;

#[test]
fn a_rope_holds_its_length_within_one_percent() {
    let mut scene = Scene::sleepless();
    let length = 2.0;
    let pivot = Vec3::new(0.0, 4.0, 0.0);
    // Taut and level with the pivot, so it swings on a full rope.
    let ball = scene.body(pivot + Vec3::X * length, Collider3D::sphere(0.1), 1.0);
    scene.world.insert(
        ball,
        Joint3D {
            anchor_b: pivot,
            kind: JointKind3D::rope(length),
            ..Joint3D::default()
        },
    );
    let (mut longest, mut shortest) = (0.0_f32, f32::MAX);
    for _ in 0..(5.0 / DT) as usize {
        scene.step();
        let now = (scene.position(ball) - pivot).length();
        longest = longest.max(now);
        shortest = shortest.min(now);
    }
    assert!(longest < length * 1.01, "stretched to {longest}");
    assert!(
        shortest > length * 0.99,
        "a swinging rope stays taut: {shortest}"
    );

    // Slack: a rope pushes nothing, so a ball tossed towards the pivot
    // comes closer than the rope's length.
    scene.body_mut(ball).velocity = (pivot - scene.position(ball)).normalize() * 3.0;
    let mut closest = f32::MAX;
    for _ in 0..20 {
        scene.step();
        closest = closest.min((scene.position(ball) - pivot).length());
    }
    assert!(closest < length * 0.9, "the rope held it out at {closest}");
}
