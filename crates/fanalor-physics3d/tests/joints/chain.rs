//! A ball-joint chain hanging and settling.

use super::*;

#[test]
fn a_ball_joint_chain_hangs_and_settles() {
    // Awake throughout: a chain asleep is at rest by sleep's tolerance,
    // and this asks where the solver itself lets it come to rest.
    let mut scene = Scene::sleepless();
    let (links, half) = (6, 0.25_f32);
    let top = Vec3::new(0.0, 5.0, 0.0);
    let mut above: Option<Entity> = None;
    let mut chain = Vec::new();
    for index in 0..links {
        // Laid out sideways, so it swings down and has to settle.
        let at = top + Vec3::X * (half + index as f32 * 2.0 * half);
        let link = scene.body(at, Collider3D::cuboid(Vec3::new(half, 0.05, 0.05)), 1.0);
        // Air and the links' own rub: a chain hung from one pin swings for
        // minutes on nothing else.
        scene.body_mut(link).angular_damping = 1.0;
        scene.body_mut(link).linear_damping = 1.0;
        let joint = Joint3D {
            b: above.map(|above| id(&scene, above)),
            anchor_a: Vec3::new(-half, 0.0, 0.0),
            anchor_b: if above.is_some() {
                Vec3::new(half, 0.0, 0.0)
            } else {
                top
            },
            ..Joint3D::default()
        };
        scene.world.insert(link, joint);
        chain.push(link);
        above = Some(link);
    }
    scene.run(20.0);
    let bottom = *chain.last().expect("links");
    let tip = anchor_of(&scene, bottom, Vec3::new(half, 0.0, 0.0));
    let length = links as f32 * 2.0 * half;
    assert!(
        (tip - (top - Vec3::Y * length)).length() < 0.01 * length,
        "the chain's end hangs at {tip}, under {top} by {length} m"
    );
    for (index, &link) in chain.iter().enumerate() {
        let speed = scene.velocity(link).length();
        assert!(speed < 0.01, "link {index} still moving at {speed} m/s");
        if index > 0 {
            let gap = anchor_of(&scene, link, Vec3::new(-half, 0.0, 0.0))
                - anchor_of(&scene, chain[index - 1], Vec3::new(half, 0.0, 0.0));
            assert!(gap.length() < 0.01, "link {index} parted by {gap}");
        }
    }
}
