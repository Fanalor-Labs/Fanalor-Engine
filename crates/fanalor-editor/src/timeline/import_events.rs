//! A model's clip's events, written to the model's import settings: the
//! clip itself is its exporter's, its events are the game's (Unity keeps
//! an imported clip's events in its import settings too). The Timeline's
//! undo of them writes the file again; the inspector's import section
//! never writes over them (`panels::inspector::model_import`).

use fanalor_assets::{AssetPath, ClipEvent, ModelImport};
use fanalor_scene::AnimationClips;

/// Writes `events` as the events of the model's clip at `path`, keeping
/// every other import setting, and answers the settings file written. The
/// store reads the clip again when the file changes, as for any edit of
/// the settings. Refused — the file left as it is — for a path that is not
/// a model's animation read into `clips`, or settings that will not read:
/// writing over them would lose what they hold.
pub(crate) fn write(
    clips: &AnimationClips,
    path: &AssetPath,
    events: &[ClipEvent],
) -> Result<AssetPath, String> {
    let (model, name) = clips
        .importer()
        .setting_name(path)
        .ok_or_else(|| format!("{} is not an animation of a model read here", path.as_str()))?;
    let root = clips.root();
    let file = ModelImport::path_for(&model);
    let mut settings = ModelImport::read(root, &model).map_err(|e| {
        format!(
            "{} will not read ({e}); its events are not written",
            file.as_str()
        )
    })?;
    if events.is_empty() {
        settings.events.remove(&name);
    } else {
        settings.events.insert(name, events.to_vec());
    }
    fanalor_scene::model::write_import(root, &model, &settings)?;
    Ok(file)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use fanalor_testkit::gltf::GltfBuilder;

    pub(crate) const MODEL: &str = "hero.gltf";

    fn path(raw: &str) -> AssetPath {
        AssetPath::new(raw).expect("a valid path")
    }

    /// A model with one node and one animation, `Walk`, moving it.
    pub(crate) fn model(root: &std::path::Path) {
        let mut b = GltfBuilder::new();
        b.add_node_json(r#"{"name":"Body"}"#);
        let times = b.add_scalars(&[0.0, 1.0]);
        let moves = b.add_vec3(&[[0.0; 3], [1.0, 0.0, 0.0]]);
        b.add_animation_json(format!(
            r#"{{"name":"Walk","samplers":[{{"input":{times},"output":{moves}}}],
              "channels":[{{"sampler":0,"target":{{"node":0,"path":"translation"}}}}]}}"#
        ));
        std::fs::write(root.join(MODEL), b.to_gltf()).expect("written");
    }

    #[test]
    fn a_model_s_clip_s_events_go_to_its_import_settings_keeping_the_rest() {
        let root = fanalor_testkit::scratch_root();
        model(&root);
        let model_path = path(MODEL);
        let kept = ModelImport {
            scale: 0.5,
            looping: ["Walk".to_owned()].into(),
            ..ModelImport::default()
        };
        fanalor_scene::model::write_import(&root, &model_path, &kept).expect("saved");
        let mut clips = AnimationClips::new(root.to_path_buf());
        let walk = path(&format!("{MODEL}#Animation/Walk"));
        clips.load(&walk);

        let events = [ClipEvent::new(0.5, "footfall")];
        let file = write(&clips, &walk, &events).expect("written");
        assert_eq!(file, ModelImport::path_for(&model_path));
        let read = ModelImport::read(&root, &model_path).expect("reads");
        assert_eq!(read.events["Walk"], events);
        assert_eq!((read.scale, read.looping), (kept.scale, kept.looping));

        // Read again, as the store does when the file changes.
        assert!(clips.reload(&walk));
        let handle = clips.load(&walk);
        assert_eq!(clips.get(handle).events, events);

        write(&clips, &walk, &[]).expect("written");
        let read = ModelImport::read(&root, &model_path).expect("reads");
        assert!(read.events.is_empty(), "none left: no entry");
        assert!(write(&clips, &path("walk.anim.ron"), &events).is_err());
    }

    #[test]
    fn settings_that_will_not_read_are_not_written_over() {
        let root = fanalor_testkit::scratch_root();
        model(&root);
        let mut clips = AnimationClips::new(root.to_path_buf());
        let walk = path(&format!("{MODEL}#Animation/Walk"));
        clips.load(&walk);
        let file = root.join(ModelImport::path_for(&path(MODEL)).as_str());
        std::fs::write(&file, "(scale: oops").expect("written");
        assert!(write(&clips, &walk, &[ClipEvent::new(0.0, "x")]).is_err());
        assert_eq!(
            std::fs::read_to_string(&file).expect("read"),
            "(scale: oops"
        );
    }

    #[test]
    fn a_model_s_clip_s_event_edit_is_undone_into_its_import_settings() {
        use crate::timeline::Timeline;
        use crate::undo::shortcut::UndoAction;
        let root = fanalor_testkit::scratch_root();
        model(&root);
        let mut clips = AnimationClips::new(root.to_path_buf());
        let walk = path(&format!("{MODEL}#Animation/Walk"));
        let handle = clips.load(&walk);
        let mut timeline = Timeline::default();
        timeline.open(&walk);
        timeline.settle_events(&walk, &clips.get(handle).events, true);

        // As the panel does: the edit into the store, settled, written.
        clips.get_mut(handle).events = vec![ClipEvent::new(0.5, "footfall")];
        timeline.settle_events(&walk, &clips.get(handle).events, true);
        timeline.events_due.insert(walk.clone());
        timeline.write_due_events(&mut clips);
        let events = |root: &std::path::Path| {
            ModelImport::read(root, &path(MODEL))
                .expect("reads")
                .events
                .get("Walk")
                .map_or(0, Vec::len)
        };
        assert_eq!(events(&root), 1);
        assert_eq!(
            timeline.can_undo_redo(&walk, clips.get(handle)),
            (true, false)
        );

        assert!(timeline.undo_redo(UndoAction::Undo, &mut clips));
        assert!(clips.get(handle).events.is_empty());
        timeline.write_due_events(&mut clips);
        assert_eq!(events(&root), 0, "the undo is written");
        assert!(timeline.undo_redo(UndoAction::Redo, &mut clips));
        timeline.write_due_events(&mut clips);
        assert_eq!(events(&root), 1, "and the redo");
        assert!(!timeline.undo_redo(UndoAction::Redo, &mut clips));
    }
}
