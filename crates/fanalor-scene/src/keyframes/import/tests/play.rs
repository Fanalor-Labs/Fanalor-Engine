//! An instance of the model playing its animations: the first when told,
//! a crossfade between two, and a layer masked to the cube.

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Quat;
use fanalor_testkit::{rotation_apart, scratch_root, Scratch};

use super::super::super::{advance, AnimationClips, AnimationPlayer, LayerBlend, PlayerLayer};
use super::{path, reference, write, MODEL};
use crate::format::ComponentRegistry;
use crate::prefab::{self, Prefabs};
use crate::{Name, Transform3D};

/// The model placed as a prefab instance: its root and the world.
fn instance(root: &Scratch) -> (World, Entity) {
    let mut prefabs = Prefabs::new(root.to_path_buf());
    let handle = prefabs.load(&path(MODEL));
    let mut world = World::new();
    let registry = ComponentRegistry::with_defaults();
    let spawned = prefab::spawn(
        &mut world,
        &registry,
        prefabs.get(handle),
        Transform3D::default(),
    )
    .expect("spawns");
    let model = spawned.root().expect("one root");
    (world, model)
}

fn named(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn transform(world: &World, entity: Entity) -> Transform3D {
    *world.get::<Transform3D>(entity).expect("a transform")
}

#[test]
fn an_instance_of_the_model_plays_its_first_animation_when_told() {
    let root = scratch_root();
    let text = write(&root, 1.0);
    let (mut world, model) = instance(&root);
    let player = world
        .get::<AnimationPlayer>(model)
        .expect("the model's player");
    assert_eq!(
        player.clip.as_ref().map(AssetPath::as_str),
        Some("models/spinner.gltf#Animation/Spin")
    );
    assert!(!player.playing, "placed still");
    let mut clips = AnimationClips::new(root.to_path_buf());
    let cube = named(&world, "Cube");
    advance(&mut world, &mut clips, 0.5);
    assert_eq!(
        transform(&world, cube).rotation,
        Quat::IDENTITY,
        "not playing"
    );

    world.get_mut::<AnimationPlayer>(model).expect("p").playing = true;
    advance(&mut world, &mut clips, 1.25);
    let gltf_q = Quat::from_array(reference(&text, 0)[0].sample(1.25));
    let turned = rotation_apart(transform(&world, cube).rotation, gltf_q);
    assert!(turned < 1e-4, "{turned} rad from glTF's");
    // Played once, it holds its last frame: a whole turn, the identity.
    advance(&mut world, &mut clips, 10.0);
    let end = rotation_apart(transform(&world, cube).rotation, Quat::IDENTITY);
    assert!(end < 1e-4, "{end}");
    assert!(!world.get::<AnimationPlayer>(model).expect("p").playing);
}

#[test]
fn two_imported_clips_crossfade_the_short_way() {
    let root = scratch_root();
    let text = write(&root, 1.0);
    let (mut world, model) = instance(&root);
    let mut clips = AnimationClips::new(root.to_path_buf());
    world.get_mut::<AnimationPlayer>(model).expect("p").playing = true;
    advance(&mut world, &mut clips, 0.5);
    world
        .get_mut::<AnimationPlayer>(model)
        .expect("p")
        .cross_fade(path(&format!("{MODEL}#Animation/Bob")), 1.0);
    advance(&mut world, &mut clips, 0.5);
    // Spin at 1 s, Bob at 0.5 s, each half.
    let spin = Quat::from_array(reference(&text, 0)[0].sample(1.0));
    let bob = Quat::from_array(reference(&text, 1)[1].sample(0.5));
    let cube = named(&world, "Cube");
    let half = rotation_apart(transform(&world, cube).rotation, spin.slerp(bob, 0.5));
    assert!(half < 1e-4, "{half} rad from the half-way slerp");
    // Only Bob moves the root: it is Bob's alone, at full weight.
    let up = transform(&world, named(&world, "Root")).translation.y;
    assert!((up - 0.5).abs() < 1e-5, "{up}");
    advance(&mut world, &mut clips, 0.5);
    let bob = Quat::from_array(reference(&text, 1)[1].sample(1.0));
    let ended = rotation_apart(transform(&world, cube).rotation, bob);
    assert!(ended < 1e-4, "the fade over, Bob alone: {ended}");
}

#[test]
fn a_layer_masked_to_the_cube_moves_it_and_its_lid_and_not_the_root() {
    let root = scratch_root();
    let text = write(&root, 1.0);
    let (mut world, model) = instance(&root);
    let mut clips = AnimationClips::new(root.to_path_buf());
    let rest = transform(&world, named(&world, "Root"));
    {
        let player = world.get_mut::<AnimationPlayer>(model).expect("p");
        player.playing = true;
        let mut layer = PlayerLayer::new(LayerBlend::Override);
        layer.player = AnimationPlayer::new(path(&format!("{MODEL}#Animation/Bob")));
        layer.mask = vec!["Import/Root/Cube".to_owned()];
        player.layers_mut().push(layer);
    }
    advance(&mut world, &mut clips, 1.0);
    let bob = reference(&text, 1);
    let cube = transform(&world, named(&world, "Cube")).rotation;
    let tipped = rotation_apart(cube, Quat::from_array(bob[1].sample(1.0)));
    assert!(tipped < 1e-4, "the cube is the layer's: {tipped}");
    let lid = transform(&world, named(&world, "Lid")).rotation;
    let lid_off = rotation_apart(lid, Quat::from_array(bob[2].sample(1.0)));
    assert!(lid_off < 1e-4, "under the mask, the lid too: {lid_off}");
    let root_now = transform(&world, named(&world, "Root"));
    assert_eq!(root_now, rest, "outside the mask, the root holds still");
}
