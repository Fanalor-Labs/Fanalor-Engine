//! What casts into each tile of the point and spot lights.

use fanalor_assets::{AssetPath, BuiltinMesh, Materials, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::View3D;

use super::DrawList3D;
use crate::lighting3d::{gather_for, Gathered3D, LampChoice3D};
use crate::{LightShadows3D, MeshInstance3D, PointLight3D, SceneId, SpotLight3D, Transform3D};

/// 10 m back from the origin, looking at it.
fn view() -> View3D {
    let placement = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
    View3D::perspective(placement, 1.0, 1.0, 0.1, None)
}

fn place(world: &mut World, at: Vec3) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    e
}

fn cube(world: &mut World, at: Vec3, edit: impl FnOnce(&mut MeshInstance3D)) {
    let e = place(world, at);
    let mut instance = MeshInstance3D::new(BuiltinMesh::Cube);
    edit(&mut instance);
    world.insert(e, instance);
}

fn gathered(world: &World) -> Gathered3D {
    let view = view();
    let mut out = gather_for(world, None, &view);
    out.fit_lamps(&view, 2048, 16, &mut LampChoice3D::default());
    out
}

/// Where each tile's casters are.
fn casters(list: &DrawList3D) -> Vec<Vec<Vec3>> {
    list.lamp_tile_draws
        .iter()
        .map(|draws| {
            list.lamp_draws[draws.start as usize..draws.end as usize]
                .iter()
                .flat_map(|d| d.instances.start..d.instances.end)
                .map(|i| &list.lamp_casters[i as usize].model)
                .map(|m| Vec3::new(m[0][3], m[1][3], m[2][3]))
                .collect()
        })
        .collect()
}

#[test]
fn each_tile_lists_what_it_sees_in_range_lit_by_the_light_and_told_to_cast() {
    let root = fanalor_testkit::scratch_root();
    std::fs::write(
        root.join("glass.material.ron"),
        "(version: 1, domain: Surface, standard: (alpha: Blend))",
    )
    .expect("written");
    let glass = AssetPath::new("glass.material.ron").expect("a path");
    let mut materials = Materials::new(root.path());
    materials.load(&glass);

    let mut world = World::new();
    let lamp = place(&mut world, Vec3::ZERO);
    world.insert(
        lamp,
        PointLight3D {
            range: 6.0,
            layers: 0b1,
            shadows: Some(LightShadows3D::default()),
            ..PointLight3D::default()
        },
    );
    let (right, below) = (Vec3::new(3.0, 0.0, 0.0), Vec3::new(0.0, -3.0, 0.0));
    cube(&mut world, right, |_| {});
    cube(&mut world, below, |_| {});
    cube(&mut world, Vec3::new(-3.0, 0.0, 0.0), |m| {
        m.cast_shadows = false
    });
    cube(&mut world, Vec3::new(0.0, 3.0, 0.0), |m| {
        m.light_layers = 0b10
    });
    cube(&mut world, Vec3::new(0.0, 0.0, -3.0), |m| {
        m.material = Some(glass)
    });
    cube(&mut world, Vec3::new(0.0, 0.0, 8.0), |_| {});
    // Before three tiles' far planes, in their corner, but out of range.
    cube(&mut world, Vec3::splat(5.0), |_| {});

    let mut meshes = Meshes::new();
    let mut list = DrawList3D::from_world(&world, &view(), &mut meshes, Some(&materials), None);
    list.cast_lamps(&gathered(&world));
    let none: Vec<Vec3> = Vec::new();
    // +X, −X, +Y, −Y, +Z, −Z.
    let expected = [&vec![right], &none, &none, &vec![below], &none, &none];
    assert_eq!(casters(&list).iter().collect::<Vec<_>>(), expected);
    // A rebuild starts without them, and so does a view none casts in.
    list.rebuild(&world, &view(), &mut meshes, Some(&materials), None);
    assert!(list.lamp_casters.is_empty() && list.lamp_tile_draws.is_empty());
    list.cast_lamps(&gathered(&world));
    world.get_mut::<PointLight3D>(lamp).expect("lit").shadows = None;
    list.cast_lamps(&gathered(&world));
    assert!(list.lamp_casters.is_empty() && list.lamp_draws.is_empty());
}

#[test]
fn two_lamps_list_one_caster_each_and_one_out_of_view_still_casts() {
    let mut world = World::new();
    // Behind the camera, which still sees what it lights.
    let behind = Vec3::new(0.0, 0.0, 12.0);
    let spot = place(&mut world, behind);
    world.insert(
        spot,
        SpotLight3D {
            range: 20.0,
            shadows: Some(LightShadows3D::default()),
            ..SpotLight3D::default()
        },
    );
    let point = place(&mut world, Vec3::ZERO);
    world.insert(
        point,
        PointLight3D {
            range: 20.0,
            shadows: Some(LightShadows3D::default()),
            ..PointLight3D::default()
        },
    );
    let unseen = Vec3::new(0.0, 0.0, 10.9);
    cube(&mut world, unseen, |_| {});
    let mut meshes = Meshes::new();
    let mut list = DrawList3D::from_world(&world, &view(), &mut meshes, None, None);
    assert!(list.instances.is_empty(), "behind the camera");
    let gathered = gathered(&world);
    list.cast_lamps(&gathered);
    let lamps = gathered.lighting.lamp_shadows.expect("both cast");
    let of = casters(&list);
    for light in lamps.lights() {
        let tiles = lamps.tiles_of(light);
        // The spot's own tile, and the point's that looks back, +Z.
        let sees = tiles.start + if tiles.len() == 6 { 4 } else { 0 };
        for tile in tiles {
            let expected = if tile == sees { vec![unseen] } else { vec![] };
            assert_eq!(of[tile], expected, "tile {tile}");
        }
    }
}
