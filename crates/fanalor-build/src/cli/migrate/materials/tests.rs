//! Which materials are refused, in what words, and that a good one is not.

use super::*;

const SURFACE: &str = "fn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().expect("in a folder")).expect("made");
    std::fs::write(path, text).expect("written");
}

fn surface(root: &Path, name: &str, shader: &str) {
    let text = format!("(version: 1, domain: Surface, shader: \"{shader}\")");
    write(root, name, &text);
}

#[test]
fn a_material_of_five_textures_is_named_with_what_to_write_and_one_of_four_is_not() {
    let root = fanalor_testkit::scratch_root();
    write(&root, "x.wgsl", SURFACE);
    for (name, count) in [("five", 5), ("four", 4)] {
        let textures: String = (0..count)
            .map(|i| format!("\"t{i}\": Color(\"{i}.png\"), "))
            .collect();
        let text =
            format!("(version: 1, domain: Surface, shader: \"x.wgsl\", textures: {{{textures}}})");
        write(&root, &format!("{name}.material.ron"), &text);
    }
    let found = refused_in(&root, &root, &root);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("five.material.ron: "), "{found:?}");
    assert!(found[0].contains("Layers(Color, [\"0.png\","), "{found:?}");
}

#[test]
fn a_shader_with_a_name_the_engine_took_is_named_with_its_line() {
    let root = fanalor_testkit::scratch_root();
    let taken = format!("fn lamp3d_shadow() {{}}\n{SURFACE}");
    write(&root, "materials/taken.wgsl", &taken);
    write(&root, "materials/good.wgsl", SURFACE);
    surface(
        &root,
        "materials/taken.material.ron",
        "materials/taken.wgsl",
    );
    surface(&root, "materials/good.material.ron", "materials/good.wgsl");
    let found = refused_in(&root, &root, &root);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("taken.material.ron: materials/taken.wgsl: wgsl:1:4: `lamp3d_shadow`"),
        "{found:?}"
    );
}

#[test]
fn any_other_shader_error_is_one_line_with_its_place() {
    let root = fanalor_testkit::scratch_root();
    // Refused on reading, and on checking what was read.
    write(
        &root,
        "a.wgsl",
        &format!("fn f() -> f32 {{ return gone; }}\n{SURFACE}"),
    );
    write(
        &root,
        "b.wgsl",
        &format!("fn f() -> f32 {{ return 1u; }}\n{SURFACE}"),
    );
    surface(&root, "a.material.ron", "a.wgsl");
    surface(&root, "b.material.ron", "b.wgsl");
    let found = refused_in(&root, &root, &root);
    assert_eq!(found.len(), 2, "{found:?}");
    for (line, shader) in found.iter().zip(["a.wgsl", "b.wgsl"]) {
        assert!(!line.contains('\n') && !line.contains('│'), "{line}");
        assert!(line.contains(&format!("{shader}: ")), "{line}");
        assert!(line.contains("at wgsl:1:"), "{line}");
    }
    assert!(found[0].contains("gone"), "{found:?}");
}

#[test]
fn what_a_load_refuses_before_the_shader_is_named_too() {
    let root = fanalor_testkit::scratch_root();
    write(&root, "x.wgsl", SURFACE);
    surface(&root, "1-missing.material.ron", "gone.wgsl");
    surface(&root, "2-outside.material.ron", "../x.wgsl");
    write(
        &root,
        "3-later.material.ron",
        "(version: 99, domain: Surface, shader: \"x.wgsl\")",
    );
    write(&root, "4-cut.material.ron", "(version: 1");
    write(
        &root,
        "5-texture.material.ron",
        "(version: 1, domain: Surface, shader: \"x.wgsl\", textures: {\"t\": Color(\"../t.png\")})",
    );
    write(
        &root,
        "6-plain.material.ron",
        "(version: 1, domain: Surface)",
    );
    let found = refused_in(&root, &root, &root);
    assert_eq!(found.len(), 5, "{found:?}");
    for (i, (line, says)) in found
        .iter()
        .zip(["gone.wgsl", "../x.wgsl", "version 99", "4-cut", "../t.png"])
        .enumerate()
    {
        assert!(line.starts_with(&format!("{}-", i + 1)), "{line}");
        assert!(line.contains(says) && !line.contains('\n'), "{line}");
    }
}

#[test]
fn a_folder_inside_an_asset_root_finds_its_shaders_from_the_root() {
    let root = fanalor_testkit::scratch_root();
    let root = root.canonicalize().expect("there");
    write(&root, "materials/good.wgsl", SURFACE);
    surface(&root, "materials/good.material.ron", "materials/good.wgsl");
    let roots = [root.clone()];
    let (folder, from) = with_root(&root.join("materials"), &roots);
    assert_eq!(from, root);
    assert_eq!(refused_in(&folder, &from, &root), Vec::<String>::new());
    assert_eq!(with_root(&root, &roots), (root.clone(), root.clone()));
    let apart = with_root(&root, &[]);
    assert_eq!(apart, (root.clone(), root));
}
