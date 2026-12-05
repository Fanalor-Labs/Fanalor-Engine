//! Skins read from files the tests write: the walker's joints, inverse
//! binds and per-vertex influences; each joint and weight type glTF
//! allows; the influences unwelded with a flat-lit mesh; and the skins
//! that cannot pose their mesh, refused with why.

use fanalor_gltf::{parse, skins, GltfError, Limits, Model};
use fanalor_testkit::gltf::{primitive, GltfBuilder};

fn no_files(uri: &str, _allowed: usize) -> Result<Vec<u8>, String> {
    panic!("nothing should be fetched, but {uri} was")
}

fn read(bytes: &[u8]) -> Result<Model, GltfError> {
    parse(bytes, &Limits::DEFAULT, &mut no_files)
}

const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

#[test]
fn the_walker_is_read_with_its_skin_and_influences() {
    let mut builder = GltfBuilder::new();
    let walker = builder.add_walker(None);
    let model = read(builder.to_gltf().as_bytes()).expect("read");

    assert_eq!(model.skins.len(), 1);
    let skin = &model.skins[0];
    assert_eq!(skin.name.as_deref(), Some("Legs"));
    assert_eq!(skin.joints, vec![walker.hip, walker.knee]);
    assert_eq!(skin.skeleton, Some(walker.hip));
    assert_eq!(skin.inverse_binds[0], IDENTITY);
    let mut down = IDENTITY;
    down[13] = -1.0;
    assert_eq!(skin.inverse_binds[1], down);
    assert_eq!(model.nodes[walker.leg].skin, Some(walker.skin));
    assert_eq!(model.nodes[walker.hip].skin, None);

    let p = &model.meshes[walker.mesh].primitives[0];
    assert_eq!(p.joints.len(), p.positions.len());
    assert_eq!(p.weights.len(), p.positions.len());
    assert_eq!(p.joints[0], [0, 1, 0, 0]);
    // The vertex at the knee is shared half and half.
    let at_knee = p
        .positions
        .iter()
        .position(|q| q[1] == 1.0)
        .expect("a vertex at the knee");
    assert_eq!(p.weights[at_knee], [0.5, 0.5, 0.0, 0.0]);
    assert!(model.warnings.is_empty(), "{:?}", model.warnings);
}

#[test]
fn skins_alone_match_what_parse_reads() {
    let mut builder = GltfBuilder::new();
    builder.add_walker(None);
    let bytes = builder.to_glb();
    let model = read(&bytes).expect("read");
    let alone = skins(&bytes, &Limits::DEFAULT, &mut no_files).expect("skins");
    assert_eq!(alone, model.skins);
}

#[test]
fn a_file_without_skins_fetches_nothing_for_them() {
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    let json = builder.to_gltf_with_buffer_uri("never.bin");
    let mut refuse = |uri: &str, _: usize| -> Result<Vec<u8>, String> {
        panic!("{uri} was fetched for a file with no skins")
    };
    assert_eq!(
        skins(json.as_bytes(), &Limits::DEFAULT, &mut refuse).expect("skins"),
        Vec::new()
    );
}

/// A one-triangle skinned mesh whose `JOINTS_0` and `WEIGHTS_0` are
/// written as `joints` (component type, bytes) and `weights` (component
/// type, normalised, bytes), with or without normals.
fn triangle_with(
    joints: (u32, Vec<u8>),
    weights: (u32, bool, Vec<u8>),
    normals: bool,
) -> GltfBuilder {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let view = builder.add_view(&joints.1);
    let joints = builder.add_accessor_json(format!(
        r#"{{"bufferView":{view},"componentType":{},"count":3,"type":"VEC4"}}"#,
        joints.0
    ));
    let view = builder.add_view(&weights.2);
    let weights = builder.add_accessor_json(format!(
        r#"{{"bufferView":{view},"componentType":{},"normalized":{},"count":3,"type":"VEC4"}}"#,
        weights.0, weights.1
    ));
    let mut attributes = vec![
        ("POSITION", positions),
        ("JOINTS_0", joints),
        ("WEIGHTS_0", weights),
    ];
    if normals {
        let normals = builder.add_vec3(&[[0.0, 0.0, 1.0]; 3]);
        attributes.push(("NORMAL", normals));
    }
    let indices = builder.add_indices(&[0, 1, 2]);
    let mesh = builder.add_mesh("Tri", &[primitive(&attributes, Some(indices), None)]);
    builder.add_node_json(r#"{"name":"Bone"}"#);
    let skin = builder.add_skin_json(r#"{"joints":[0]}"#);
    builder.add_node_json(format!(r#"{{"name":"Tri","mesh":{mesh},"skin":{skin}}}"#));
    builder
}

fn shorts(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[test]
fn byte_joints_and_normalised_weights_are_read_as_gltf_says() {
    let byte_joints = (5121, vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    let byte_weights = (5121, true, vec![255, 0, 0, 0, 51, 204, 0, 0, 0, 0, 0, 255]);
    let model = read(
        triangle_with(byte_joints, byte_weights, true)
            .to_gltf()
            .as_bytes(),
    )
    .expect("bytes");
    let p = &model.meshes[0].primitives[0];
    assert_eq!(p.joints, vec![[0, 1, 2, 3], [4, 5, 6, 7], [8, 9, 10, 11]]);
    assert_eq!(p.weights[0], [1.0, 0.0, 0.0, 0.0]);
    assert!((p.weights[1][0] - 0.2).abs() < 1e-6 && (p.weights[1][1] - 0.8).abs() < 1e-6);

    let short_joints = (5123, shorts(&[300, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]));
    let short_weights = (
        5123,
        true,
        shorts(&[65535, 0, 0, 0, 0, 65535, 0, 0, 0, 0, 65535, 0]),
    );
    let model = read(
        triangle_with(short_joints, short_weights, true)
            .to_gltf()
            .as_bytes(),
    )
    .expect("shorts");
    let p = &model.meshes[0].primitives[0];
    assert_eq!(p.joints[0], [300, 0, 0, 0]);
    assert_eq!(p.weights[2], [0.0, 0.0, 1.0, 0.0]);

    let float_weights = (5126, false, floats(&[0.25; 12]));
    let model = read(
        triangle_with((5121, vec![0; 12]), float_weights, true)
            .to_gltf()
            .as_bytes(),
    )
    .expect("floats");
    assert_eq!(model.meshes[0].primitives[0].weights[1], [0.25; 4]);
}

#[test]
fn influences_are_unwelded_with_a_flat_lit_mesh() {
    let joints = (5121, vec![0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]);
    let weights = (5126, false, floats(&[1.0, 0.0, 0.0, 0.0].repeat(3)));
    let model = read(triangle_with(joints, weights, false).to_gltf().as_bytes()).expect("read");
    let p = &model.meshes[0].primitives[0];
    assert_eq!(p.joints.len(), p.positions.len());
    assert_eq!(p.weights.len(), p.positions.len());
    for (i, &index) in p.indices.iter().enumerate() {
        let position = p.positions[index as usize];
        let expected = if position == [1.0, 0.0, 0.0] {
            1
        } else if position == [0.0, 1.0, 0.0] {
            2
        } else {
            0
        };
        assert_eq!(p.joints[index as usize][0], expected, "corner {i}");
    }
}

#[test]
fn joints_or_weights_of_the_wrong_type_are_refused() {
    let float_joints = triangle_with(
        (5126, floats(&[0.0; 12])),
        (5126, false, floats(&[1.0; 12])),
        true,
    );
    let err = read(float_joints.to_gltf().as_bytes()).expect_err("float joints");
    assert!(err.to_string().contains("joints must be"), "{err}");

    let signed_weights = triangle_with((5121, vec![0; 12]), (5122, true, vec![0; 24]), true);
    let err = read(signed_weights.to_gltf().as_bytes()).expect_err("signed weights");
    assert!(err.to_string().contains("weights must be"), "{err}");
}

#[test]
fn joints_without_weights_are_refused() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let joints = builder.add_joints(&[[0; 4]; 3]);
    builder.add_mesh(
        "Tri",
        &[primitive(
            &[("POSITION", positions), ("JOINTS_0", joints)],
            None,
            None,
        )],
    );
    let err = read(builder.to_gltf().as_bytes()).expect_err("unpaired");
    assert!(matches!(err, GltfError::Primitive { .. }), "{err}");
}

/// A triangle skinned to two bare joints by the skin JSON `skin` writes.
fn triangle_skinned_by(skin: impl FnOnce(&mut GltfBuilder) -> String) -> GltfBuilder {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let mesh = builder.add_mesh("Tri", &[primitive(&[("POSITION", positions)], None, None)]);
    builder.add_node_json(r#"{"name":"A"}"#);
    builder.add_node_json(r#"{"name":"B"}"#);
    let json = skin(&mut builder);
    let skin = builder.add_skin_json(json);
    builder.add_node_json(format!(r#"{{"name":"Tri","mesh":{mesh},"skin":{skin}}}"#));
    builder
}

#[test]
fn a_skin_without_inverse_binds_binds_each_joint_at_the_identity() {
    let builder = triangle_skinned_by(|_| r#"{"joints":[0,1]}"#.to_owned());
    let model = read(builder.to_gltf().as_bytes()).expect("read");
    assert_eq!(model.skins[0].inverse_binds, vec![IDENTITY; 2]);
}

#[test]
fn skins_that_cannot_pose_their_mesh_are_refused() {
    let too_few = triangle_skinned_by(|b| {
        let binds = b.add_mat4(&[IDENTITY]);
        format!(r#"{{"joints":[0,1],"inverseBindMatrices":{binds}}}"#)
    });
    let err = read(too_few.to_gltf().as_bytes()).expect_err("too few");
    assert!(
        matches!(&err, GltfError::Skin { skin: 0, reason } if reason.contains("2 joints but 1")),
        "{err}"
    );

    let mut broken = IDENTITY;
    broken[5] = f32::NAN;
    let not_finite = triangle_skinned_by(|b| {
        let binds = b.add_mat4(&[IDENTITY, broken]);
        format!(r#"{{"joints":[0,1],"inverseBindMatrices":{binds}}}"#)
    });
    let err = read(not_finite.to_gltf().as_bytes()).expect_err("nan");
    assert!(err.to_string().contains("matrix 1 is not finite"), "{err}");

    let not_mat4 = triangle_skinned_by(|b| {
        let binds = b.add_vec4(&[[1.0; 4]; 8]);
        format!(r#"{{"joints":[0,1],"inverseBindMatrices":{binds}}}"#)
    });
    let err = read(not_mat4.to_gltf().as_bytes()).expect_err("vec4");
    assert!(err.to_string().contains("must be MAT4"), "{err}");
}
