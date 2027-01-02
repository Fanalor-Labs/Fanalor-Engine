//! The engine's assets a new game starts with, built into this library
//! from the engine repository's `assets/`, so a game is made the same from
//! the engine's own `cargo xtask` and from anything else that links this —
//! with no engine checkout to copy from.

/// Each asset by its path under the asset root.
const ASSETS: [(&str, &[u8]); 15] = [
    (
        "default.layers.ron",
        include_bytes!("../../../../assets/default.layers.ron"),
    ),
    (
        "default.buses.ron",
        include_bytes!("../../../../assets/default.buses.ron"),
    ),
    (
        "fonts/Ubuntu-Light.ttf",
        include_bytes!("../../../../assets/fonts/Ubuntu-Light.ttf"),
    ),
    (
        "fonts/UFL.txt",
        include_bytes!("../../../../assets/fonts/UFL.txt"),
    ),
    (
        "prefabs/options.prefab.ron",
        include_bytes!("../../../../assets/prefabs/options.prefab.ron"),
    ),
    (
        "prefabs/lobby.prefab.ron",
        include_bytes!("../../../../assets/prefabs/lobby.prefab.ron"),
    ),
    (
        "default.input.ron",
        include_bytes!("../../../../assets/default.input.ron"),
    ),
    (
        "sprites/checker.png",
        include_bytes!("../../../../assets/sprites/checker.png"),
    ),
    (
        "materials/ground.material.ron",
        include_bytes!("../../../../assets/materials/ground.material.ron"),
    ),
    (
        "materials/ground.wgsl",
        include_bytes!("../../../../assets/materials/ground.wgsl"),
    ),
    (
        "textures/ground/earth.png",
        include_bytes!("../../../../assets/textures/ground/earth.png"),
    ),
    (
        "textures/ground/grass.png",
        include_bytes!("../../../../assets/textures/ground/grass.png"),
    ),
    (
        "textures/ground/rock.png",
        include_bytes!("../../../../assets/textures/ground/rock.png"),
    ),
    (
        "textures/ground/sand.png",
        include_bytes!("../../../../assets/textures/ground/sand.png"),
    ),
    (
        "textures/ground/weights.png",
        include_bytes!("../../../../assets/textures/ground/weights.png"),
    ),
];

/// The bytes of the engine's asset at `path`, if a game may start with it.
pub(super) fn bytes(path: &str) -> Option<&'static [u8]> {
    ASSETS
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_asset_is_the_engine_s_as_it_is_on_disk() {
        let engine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for (path, built_in) in ASSETS {
            let on_disk = std::fs::read(engine.join(path)).expect("the engine's asset");
            assert_eq!(on_disk, built_in, "{path}");
        }
        let every_copied = crate::new_game::Dimension::D2
            .copied()
            .chain(crate::new_game::Dimension::D3.copied());
        for path in every_copied {
            assert!(bytes(path).is_some(), "{path} is built in");
        }
    }
}
