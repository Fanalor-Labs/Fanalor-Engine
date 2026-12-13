//! The open scene's unsaved changes, written beside its file when the GPU
//! device is lost.
//!
//! While the device is lost egui does not run, so the editor can neither
//! ask "save changes?" nor be saved from its menu, and a close goes ahead
//! at once. The device is made again at once (decision d158) and the UI
//! comes back with the scene as it was — but a device lost on every try is
//! left lost (stage 165), and so `App::with_device_lost` runs
//! [`Editor::recover`] once, on the frame the first loss is noticed: the
//! safety net in case the UI never comes back. Saving a
//! scene needs no GPU, so the changes are written — to a recovery file
//! next to the scene, not over it: the author never asked for that save,
//! and opening the copy shows what it holds before anything is replaced.
//! Unity keeps its backup scenes for a crash the same way, apart from the
//! scene. Only the scene is written; an open atlas or surface document's
//! unsaved edits are not (the decision's "Not yet").

use std::path::{Path, PathBuf};

use fanalor_assets::AssetPath;
use fanalor_ecs::World;

use crate::editor::Editor;

/// What a recovery file's name adds before `.ron`.
const RECOVERED: &str = ".recovered";

impl Editor {
    /// Writes the open scene, if it has unsaved changes, to its recovery
    /// file under `asset_root`, and says where in the log. While playing,
    /// what is written is the authored scene Stop would put back, not the
    /// world play changed.
    pub(crate) fn recover(&self, world: &World, asset_root: &Path) {
        if !self.document.is_dirty(&self.history) {
            log::info!("the GPU device was lost; the open scene had no unsaved changes");
            return;
        }
        // Only while play runs over a copy: what Stop would put back.
        let made;
        let file = match self.play.authored() {
            Some(authored) => authored,
            None => match fanalor_scene::format::to_scene_file(world, &self.registry) {
                Ok(file) => {
                    made = file;
                    &made
                }
                Err(e) => {
                    log::error!(
                        "the GPU device was lost and the scene's unsaved changes could not be \
                         written: {e}"
                    );
                    return;
                }
            },
        };
        let path = recovery_path(self.document.path(), asset_root);
        // The scene's folder exists unless it was moved from under it.
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .map_err(|e| e.to_string())
            .and_then(|()| fanalor_scene::format::write(file, &path).map_err(|e| e.to_string()));
        match written {
            Ok(()) => log::error!(
                "the GPU device was lost: the scene's unsaved changes are in {}; the editor \
                 draws nothing more, so close it and open that file",
                path.display()
            ),
            Err(e) => log::error!(
                "the GPU device was lost and the scene's unsaved changes could not be written \
                 to {}: {e}",
                path.display()
            ),
        }
    }
}

/// Where the scene at `scene` (`None` while untitled) is recovered to:
/// beside it, `level.ron` as `level.recovered.ron`; an untitled scene as
/// `untitled.recovered.ron` at the asset root.
fn recovery_path(scene: Option<&AssetPath>, asset_root: &Path) -> PathBuf {
    let relative = scene.map_or("untitled.ron", AssetPath::as_str);
    let stem = relative.strip_suffix(".ron").unwrap_or(relative);
    asset_root.join(format!("{stem}{RECOVERED}.ron"))
}

#[cfg(test)]
mod tests {
    use fanalor_scene::{SceneId, Sprite2D};

    use super::*;
    use crate::undo::SceneView;

    /// What the history watches, nothing selected.
    fn view<'a>(world: &'a World, editor: &'a Editor) -> SceneView<'a> {
        SceneView {
            world,
            registry: &editor.registry,
            selected: Vec::new(),
        }
    }

    /// An editor over a scene at `scenes/level.ron` with one spawn into
    /// `world` it has not saved.
    fn dirty_editor(world: &mut World) -> Editor {
        let mut editor = Editor::default();
        let level = AssetPath::new("scenes/level.ron").expect("a valid path");
        editor.document.replaced(Some(level), &editor.history);
        let mut history = std::mem::take(&mut editor.history);
        history.begin("spawn", view(world, &editor), []);
        let entity = world.spawn();
        let id = SceneId::new();
        world.insert(entity, id);
        world.insert(entity, Sprite2D::default());
        history.commit_including(view(world, &editor), [id]);
        editor.history = history;
        editor
    }

    #[test]
    fn unsaved_changes_land_in_the_recovery_file_and_a_clean_scene_writes_none() {
        let root = fanalor_testkit::scratch_root();
        let recovered = root.path().join("scenes/level.recovered.ron");

        let mut clean = World::new();
        Editor::default().recover(&clean, root.path());
        assert!(!recovered.exists(), "nothing unsaved, nothing written");

        let editor = dirty_editor(&mut clean);
        assert!(editor.document.is_dirty(&editor.history));
        editor.recover(&clean, root.path());
        let text = std::fs::read_to_string(&recovered).expect("the recovery file is written");
        assert!(text.contains("Sprite2D"), "{text}");
        assert!(
            !root.path().join("scenes/level.ron").exists(),
            "the scene's own file is left alone"
        );
    }

    #[test]
    fn a_scene_is_recovered_beside_itself_and_an_untitled_one_at_the_root() {
        let root = Path::new("/project/assets");
        let level = AssetPath::new("scenes/level.ron").expect("a valid path");
        assert_eq!(
            recovery_path(Some(&level), root),
            root.join("scenes/level.recovered.ron")
        );
        assert_eq!(
            recovery_path(None, root),
            root.join("untitled.recovered.ron")
        );
    }
}
