//! The conversion on its own: a cubic curve too sharp for the pieces a
//! segment may be cut into, said; and a node named as its sibling's mesh
//! part, which a path cannot tell apart.

use fanalor_assets::fanalor_gltf::{
    Animation, Channel, ChannelTarget, Interpolation, MeshOutline, Node, Outline, PrimitiveOutline,
};

use super::super::convert::{clip_of, node_paths};
use super::super::{MAX_KEYS, MAX_PIECES};

fn node(name: &str, children: Vec<usize>, mesh: Option<usize>) -> Node {
    Node {
        name: Some(name.to_owned()),
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        children,
        mesh,
        camera: None,
        light: None,
        skin: None,
    }
}

/// A one-second cubic scale on node 0, leaving 0 with slope `slope` and
/// coming back to 0 with the same slope.
fn swing(slope: f32) -> Animation {
    Animation {
        name: None,
        channels: vec![Channel {
            node: 0,
            target: ChannelTarget::Scale,
            interpolation: Interpolation::CubicSpline,
            times: vec![0.0, 1.0],
            values: vec![
                [0.0; 4],
                [0.0; 4],
                [slope, slope, slope, 0.0],
                [slope, slope, slope, 0.0],
                [0.0; 4],
                [0.0; 4],
            ],
        }],
    }
}

#[test]
fn a_curve_too_sharp_for_the_most_pieces_is_keyed_as_closely_and_said() {
    let paths = [Some("Import/A".to_owned())];
    let mut budget = MAX_KEYS;
    let gentle = clip_of(&swing(1.0), &paths, false, &mut budget);
    assert!(!gentle.rough && !gentle.capped);
    assert!(gentle.clip.tracks[0].keys.len() < MAX_PIECES);

    let mut budget = MAX_KEYS;
    let sharp = clip_of(&swing(1e5), &paths, false, &mut budget);
    assert!(sharp.rough, "said, not silent");
    assert!(!sharp.capped);
    assert_eq!(
        sharp.clip.tracks[0].keys.len(),
        MAX_PIECES + 1,
        "cut as finely as allowed"
    );
}

#[test]
fn a_node_named_as_its_siblings_mesh_part_cannot_be_named() {
    // `Cube` draws two primitives: the second is an entity `Cube 1` under
    // it, beside the child node the file also calls `Cube 1`.
    let outline = Outline {
        meshes: vec![MeshOutline {
            name: None,
            primitives: vec![
                PrimitiveOutline {
                    index: 0,
                    material: None,
                    bounds: None,
                },
                PrimitiveOutline {
                    index: 1,
                    material: None,
                    bounds: None,
                },
            ],
        }],
        nodes: vec![
            node("Cube", vec![1, 2], Some(0)),
            node("Cube 1", vec![], None),
            node("Lid", vec![], None),
        ],
        roots: vec![0],
        ..Outline::default()
    };
    assert_eq!(
        node_paths(&outline, true),
        [
            Some("Import/Cube".to_owned()),
            None,
            Some("Import/Cube/Lid".to_owned())
        ]
    );
}
