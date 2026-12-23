//! A material's `vertex_offset_max` (#259): what a mesh's world box grows
//! by, so a mesh its `vertex_offset()` moves into view, or into a shadow
//! cascade, is not culled at its own box.

use fanalor_assets::{AssetPath, BuiltinMesh, Materials, Meshes};
use fanalor_ecs::World;
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{Aabb3, ShadowCascades3D, ShadowSettings3D, View3D};

use super::DrawList3D;
use crate::{MeshInstance3D, SceneId, Transform3D};

/// At the origin looking down −Z, 90° wide: at 4 m ahead it sees 4 m to
/// each side.
fn view() -> View3D {
    View3D::perspective(
        Affine3A::IDENTITY,
        std::f32::consts::FRAC_PI_2,
        1.0,
        0.1,
        None,
    )
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

/// A store holding `sway`, whose shader moves its vertices and whose
/// margin is a metre; `still`, the same margin without the hook; and
/// `loose`, the hook without a margin.
fn materials() -> (fanalor_testkit::Scratch, Materials) {
    let root = fanalor_testkit::scratch_root();
    let write = |name: &str, text: &str| {
        let at = root.join(name);
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("folders");
        std::fs::write(at, text).expect("written");
    };
    let surface =
        "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n";
    write(
        "m/sway.wgsl",
        &format!(
            "{surface}fn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    return vec3<f32>(-1.0, 0.0, 0.0);\n}}\n"
        ),
    );
    write("m/still.wgsl", surface);
    let margin = r#"uniforms: {"vertex_offset_max": Float(1.0)}"#;
    for (name, shader, uniforms) in [
        ("sway", "sway", margin),
        ("still", "still", margin),
        ("loose", "sway", ""),
    ] {
        write(
            &format!("m/{name}.material.ron"),
            &format!(r#"(version: 1, domain: Surface, shader: "m/{shader}.wgsl", {uniforms})"#),
        );
    }
    let mut materials = Materials::new(root.path());
    for name in ["sway", "still", "loose"] {
        let handle = materials.load(&path(&format!("m/{name}.material.ron")));
        assert_eq!(materials.get(handle).and_then(|m| m.error.clone()), None);
    }
    (root, materials)
}

/// A world of one unit cube at `at`, drawn through `material`.
fn cube_at(at: Vec3, material: Option<&str>) -> World {
    let mut world = World::new();
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    let mut instance = MeshInstance3D::new(BuiltinMesh::Cube);
    instance.material = material.map(|m| path(&format!("m/{m}.material.ron")));
    world.insert(e, instance);
    world
}

#[test]
fn a_moved_mesh_past_the_view_s_edge_is_drawn_by_its_margin() {
    let (_root, materials) = materials();
    // 4.5 m ahead — the cube's far face — the view ends at x = 4.5; the
    // cube spans 5.5 to 6.5, and its hook moves it a metre back in.
    let at = Vec3::new(6.0, 0.0, -4.0);
    let own = Aabb3::new(at - 0.5, at + 0.5);
    assert!(!view().frustum().intersects(&own), "outside by its own box");
    let mut meshes = Meshes::new();
    let drawn = |name: Option<&str>, meshes: &mut Meshes| {
        let world = cube_at(at, name);
        let list = DrawList3D::from_world(&world, &view(), meshes, Some(&materials), None);
        list.instances.len()
    };
    assert_eq!(drawn(Some("sway"), &mut meshes), 1, "kept by its margin");
    assert_eq!(drawn(None, &mut meshes), 0, "the standard culled");
    assert_eq!(drawn(Some("still"), &mut meshes), 0, "no hook, no margin");
    assert_eq!(drawn(Some("loose"), &mut meshes), 0, "no margin named");
    // Its box, grown, is what it is lit and framed by.
    let world = cube_at(at, Some("sway"));
    let list = DrawList3D::from_world(&world, &view(), &mut meshes, Some(&materials), None);
    assert_eq!(list.gathered_bounds(), Some(Aabb3::new(at - 1.5, at + 1.5)));
}

#[test]
fn a_moved_mesh_past_a_cascade_casts_into_it_by_its_margin() {
    let (_root, materials) = materials();
    let view = view();
    let direction = Vec3::new(0.0, -1.0, -1.0).normalize();
    let settings = ShadowSettings3D {
        cascades: 1,
        max_distance: 20.0,
        ..ShadowSettings3D::default()
    };
    let shadow = ShadowCascades3D::fit(&view, 0, direction, &settings, 1024).expect("fits");
    let cascade = &shadow.cascades[0];
    // Walk a cube out along +X until its own box leaves the cascade while
    // its grown one still reaches it.
    let unit = |x: f32| {
        let at = Vec3::new(x, 0.0, -10.0);
        Aabb3::new(at - 0.5, at + 0.5)
    };
    let x = (0..4000)
        .map(|i| i as f32 * 0.05)
        .find(|&x| !cascade.may_shadow(&unit(x)))
        .expect("a cube far enough aside leaves the cascade");
    let grown = Aabb3::new(unit(x).min - 1.0, unit(x).max + 1.0);
    assert!(cascade.may_shadow(&grown), "within a metre");
    let mut meshes = Meshes::new();
    let mut casters = |name: Option<&str>| {
        let world = cube_at(Vec3::new(x, 0.0, -10.0), name);
        let mut list = DrawList3D::from_world(&world, &view, &mut meshes, Some(&materials), None);
        list.cast_shadows(Some(&shadow));
        list.cascade_draws[0].len()
    };
    assert_eq!(casters(Some("sway")), 1, "cast by its margin");
    assert_eq!(casters(None), 0, "the standard out of the cascade");
}
