//! A model's skins: which nodes are a skinned mesh's joints, and where
//! each was when the mesh was bound to it.

/// One glTF skin.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Skin {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// Its joints, indices into [`Model::nodes`](crate::Model::nodes), in
    /// the order a primitive's `JOINTS_0` names them.
    pub joints: Vec<usize>,
    /// The node the file names as the skeleton's root, if any.
    pub skeleton: Option<usize>,
    /// One per joint: the inverse of the joint's world matrix at bind,
    /// column-major 4×4 — the identity where the file gives none.
    pub inverse_binds: Vec<[f32; 16]>,
}

/// The column-major 4×4 identity.
pub(crate) const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];
