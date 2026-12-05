//! A clip keying 3D lights and meshes: a torch flickering, a mesh flashing.

use fanalor_ecs::World;

use super::*;
use crate::{MeshInstance3D, PointLight3D, Transform3D};

/// A torch's flicker: its energy stepping 1, 0.4, 1.3, 0.7 every tenth of
/// a second, looping; its colour warming between; its reach breathing.
const FLICKER: &str = r#"(
    looping: true,
    length: 0.4,
    tracks: [
        (target: "flame", property: Light3DEnergy, keys: [
            (time: 0.0, value: Float(1.0), ease: Step),
            (time: 0.1, value: Float(0.4), ease: Step),
            (time: 0.2, value: Float(1.3), ease: Step),
            (time: 0.3, value: Float(0.7), ease: Step),
        ]),
        (target: "flame", property: Light3DColor, keys: [
            (time: 0.0, value: Color((1.0, 0.6, 0.2, 1.0))),
            (time: 0.4, value: Color((1.0, 0.8, 0.4, 1.0))),
        ]),
        (target: "flame", property: Light3DRange, keys: [
            (time: 0.0, value: Float(4.0)),
            (time: 0.4, value: Float(6.0)),
        ]),
        (property: MeshColor, keys: [
            (time: 0.0, value: Color((1.0, 1.0, 1.0, 1.0))),
            (time: 0.2, value: Color((1.0, 0.0, 0.0, 1.0))),
        ]),
    ],
)"#;

#[test]
fn a_torch_flickers_its_light_and_flashes_its_mesh() {
    let clips = &mut store_with("torch.anim.ron", FLICKER);
    let mut world = World::new();
    let torch = world.spawn();
    world.insert(torch, SceneId::new());
    world.insert(torch, Transform3D::default());
    world.insert(torch, MeshInstance3D::default());
    world.insert(torch, AnimationPlayer::new(path("torch.anim.ron")));
    let flame = world.spawn();
    world.insert(flame, SceneId::new());
    world.insert(flame, Name::new("flame"));
    world.insert(flame, Transform3D::default());
    world.insert(flame, PointLight3D::default());
    set_parent(&mut world, flame, torch).expect("a plain reparent");
    resolve_parents(&mut world);
    let light = |world: &World| *world.get::<PointLight3D>(flame).expect("a light");

    // Each frame lands inside a step: the energy is that step's, exactly.
    let mut seen = Vec::new();
    for delta in [0.05, 0.1, 0.1, 0.1, 0.1] {
        advance(&mut world, clips, delta);
        seen.push(light(&world).energy);
    }
    assert_eq!(seen, [1.0, 0.4, 1.3, 0.7, 1.0], "looped round to the first");
    // At 0.05 s into the second loop.
    let lit = light(&world);
    assert!((lit.color[1] - 0.625).abs() < 1e-5, "{:?}", lit.color);
    assert!((lit.range - 4.25).abs() < 1e-5, "{}", lit.range);
    advance(&mut world, clips, 0.05);
    let lit = light(&world);
    assert!((lit.color[1] - 0.65).abs() < 1e-5, "{:?}", lit.color);
    assert!((lit.range - 4.5).abs() < 1e-5, "{}", lit.range);
    let flash = world.get::<MeshInstance3D>(torch).expect("a mesh").color;
    assert!((flash[1] - 0.5).abs() < 1e-5, "half way to red: {flash:?}");
}
