//! A model's clips' events in its import settings are the Timeline's
//! (stage 175): it writes them as they are edited, and the section never
//! edits them. So the section's draft takes them from the file whenever it
//! reads it, and its Save writes them as the file has them then — a
//! Timeline edit since the draft was read is never written over.

use std::path::Path;

use fanalor_assets::{AssetPath, ModelImport};

/// `draft` with `disk`'s events.
pub(super) fn of_disk(mut draft: ModelImport, disk: &ModelImport) -> ModelImport {
    draft.events = disk.events.clone();
    draft
}

/// Whether `a` and `b` differ in anything but their events.
pub(super) fn differ_besides(a: &ModelImport, b: &ModelImport) -> bool {
    of_disk(a.clone(), b) != *b
}

/// Writes `settings` as `model`'s import settings under `root`, with the
/// events the file holds now (those of `settings` when it will not read),
/// and answers what was written.
pub(super) fn save(
    root: &Path,
    model: &AssetPath,
    settings: &ModelImport,
) -> Result<ModelImport, String> {
    let written = match ModelImport::read(root, model) {
        Ok(disk) => of_disk(settings.clone(), &disk),
        Err(_) => settings.clone(),
    };
    fanalor_scene::model::write_import(root, model, &written)?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::import_events;
    use fanalor_assets::ClipEvent;
    use fanalor_scene::AnimationClips;

    #[test]
    fn a_save_after_the_timeline_added_events_keeps_them() {
        let root = fanalor_testkit::scratch_root();
        import_events::tests::model(&root);
        let model = AssetPath::new(import_events::tests::MODEL).expect("valid");
        // The section's draft: read, then its scale edited, unsaved.
        let mut draft = ModelImport::read(&root, &model).expect("reads");
        draft.scale = 0.5;

        // The Timeline adds an event meanwhile.
        let mut clips = AnimationClips::new(root.to_path_buf());
        let walk = AssetPath::new(&format!("{}#Animation/Walk", model.as_str())).expect("valid");
        clips.load(&walk);
        let events = [ClipEvent::new(0.5, "footfall")];
        import_events::write(&clips, &walk, &events).expect("written");

        // Following the disk takes the events and keeps the edit, with no
        // conflict said: only the events moved.
        let disk = ModelImport::read(&root, &model).expect("reads");
        let followed = of_disk(draft.clone(), &disk);
        assert_eq!(followed.events["Walk"], events);
        assert_eq!(followed.scale, 0.5);
        assert!(!differ_besides(&ModelImport::default(), &disk));
        assert!(differ_besides(&draft, &disk), "the scale differs");

        // Even saved from the stale draft, the events stay.
        let written = save(&root, &model, &draft).expect("saved");
        let read = ModelImport::read(&root, &model).expect("reads");
        assert_eq!(read, written);
        assert_eq!(read.scale, 0.5);
        assert_eq!(read.events["Walk"], events);
    }
}
