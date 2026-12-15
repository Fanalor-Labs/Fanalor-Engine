//! Each node of a model as its prefab names it, and what its name asks for
//! (stage 174): one reading shared by the prefab's records
//! ([`super::records`]) and the clips and skins that find entities by
//! their names' path ([`crate::keyframes::import::node_paths`]), so a
//! node renamed for collision is found under the name its entity has —
//! Godot rewrites an animation's track paths on such a rename alike
//! (`resource_importer_scene.cpp`, `r_node_renames`).
//!
//! - **A node named for collision** ([`collision_name`]) is named without
//!   its suffix or prefix — unless a sibling holds that name already, its
//!   file's own or one given earlier in the file's order (`Wall-col`
//!   beside `Wall`): it then keeps the file's name, as Godot's importer
//!   skips a rename its parent has a child for. Its collider is made
//!   either way.
//! - **A render mesh's own collision meshes**: a plain node with a mesh is
//!   a render mesh, and a prefixed node whose name left is the render
//!   mesh's, alone or with `_NN` (`UCX_Arch`, `UCX_Arch_01` for `Arch`, in
//!   any case, anywhere in the model), is one of its collision meshes. A
//!   render mesh with any does not also take the import settings'
//!   `colliders:` — custom collision replaces generated, as Unreal's does,
//!   so an arch its hulls leave open stays open.
//! - **A prefixed node no render mesh pairs** is still a collider and
//!   never drawn. Unreal's Interchange importer draws such a mesh instead
//!   and warns; a level's boxes need no render twin, so here it stays a
//!   collider, and how many are unpaired is said once
//!   (`docs/decisions/174-a-models-collision-meshes-are-named-col-and-ucx.md`).

use std::collections::{HashMap, HashSet};

use fanalor_assets::fanalor_gltf::Outline;

use super::collision_name::{self, CollisionKind};
use super::record_path::display_name;

/// Every node of a model, named and read as its prefab makes it.
#[derive(Debug, Clone, Default)]
pub(crate) struct NodeNames {
    /// Each node's entity name, by the outline's index. A node outside the
    /// scene's tree has its file's.
    pub(crate) names: Vec<String>,
    /// What each node's name asks its mesh to be: `None` for a plain node,
    /// or every node when names are not read.
    pub(crate) collision: Vec<Option<CollisionKind>>,
    /// Render meshes a prefixed node gives collision meshes: they take no
    /// collider from the import settings.
    pub(crate) paired: Vec<bool>,
    /// Prefixed nodes in the tree no render mesh pairs.
    pub(crate) unpaired: usize,
}

impl NodeNames {
    /// `outline`'s nodes, their names read for collision when `read` (the
    /// import settings' `collision_names`).
    pub(crate) fn of(outline: &Outline, read: bool) -> Self {
        let count = outline.nodes.len();
        let mut out = Self {
            names: outline
                .nodes
                .iter()
                .map(|n| display_name(n.name.as_deref()).to_owned())
                .collect(),
            collision: vec![None; count],
            paired: vec![false; count],
            unpaired: 0,
        };
        // Each prefixed node's name left, to pair with a render mesh.
        let mut prefixed: Vec<String> = Vec::new();
        // Render meshes by their names in lower case.
        let mut renders: HashMap<String, Vec<usize>> = HashMap::new();
        let mut seen = vec![false; count];
        let mut stack = vec![outline.roots.clone()];
        while let Some(siblings) = stack.pop() {
            let siblings: Vec<usize> = siblings
                .into_iter()
                .filter(|&s| s < count && !std::mem::replace(&mut seen[s], true))
                .collect();
            let mut taken: HashSet<String> =
                siblings.iter().map(|&s| out.names[s].clone()).collect();
            for &node in &siblings {
                let named = read
                    .then(|| collision_name::parse(outline.nodes[node].name.as_deref()?))
                    .flatten();
                match named {
                    Some(named) => {
                        out.collision[node] = Some(named.kind);
                        let left = display_name(Some(&named.name)).to_owned();
                        if taken.insert(left.clone()) {
                            out.names[node] = left;
                        }
                        if named.prefixed {
                            prefixed.push(named.name.to_ascii_lowercase());
                        }
                    }
                    None if outline.nodes[node].mesh.is_some() => renders
                        .entry(out.names[node].to_ascii_lowercase())
                        .or_default()
                        .push(node),
                    None => {}
                }
                stack.push(outline.nodes[node].children.clone());
            }
        }
        for name in &prefixed {
            let numbered = name
                .rsplit_once('_')
                .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .map(|(render, _)| render);
            let pairs = [Some(name.as_str()), numbered]
                .into_iter()
                .flatten()
                .filter_map(|n| renders.get(n))
                .flatten();
            let mut any = false;
            for &render in pairs {
                out.paired[render] = true;
                any = true;
            }
            out.unpaired += usize::from(!any);
        }
        out
    }
}
