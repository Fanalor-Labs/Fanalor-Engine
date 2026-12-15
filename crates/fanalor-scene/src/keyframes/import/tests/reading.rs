//! How a model is read for its clips: under the caps it is given, and
//! with a broken settings file said once, not on every read; its clips'
//! events from its import settings.

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_testkit::scratch_root;

use super::super::super::AnimationClips;
use super::{path, write, MODEL};

#[test]
fn a_model_is_read_under_the_caps_it_is_given() {
    let root = scratch_root();
    write(&root, 1.0);
    let spin = path(&format!("{MODEL}#Animation/Spin"));

    let mut tight = AnimationClips::new(root.to_path_buf());
    let mut caps = Limits::DEFAULT;
    caps.animation_keys = 4;
    tight.importer_mut().1.set_limits(caps);
    let handle = tight.load(&spin);
    assert!(tight.get(handle).is_empty(), "refused under its caps");

    let mut raised = AnimationClips::new(root.to_path_buf());
    let mut caps = Limits::DEFAULT;
    caps.animation_keys = Limits::DEFAULT.animation_keys * 2;
    raised.importer_mut().1.set_limits(caps);
    let handle = raised.load(&spin);
    assert!(!raised.get(handle).is_empty());
}

#[test]
fn a_broken_settings_file_is_said_once_across_reads() {
    let root = scratch_root();
    write(&root, 1.0);
    std::fs::write(root.join("models/spinner.gltf.import.ron"), "(looping: [").expect("written");
    let mut clips = AnimationClips::new(root.to_path_buf());
    let spin = clips.load(&path(&format!("{MODEL}#Animation/Spin")));
    assert!(!clips.get(spin).looping, "the defaults");
    let model = path(MODEL);
    let settings_lines = |clips: &AnimationClips| {
        clips.importer().warned[&model]
            .iter()
            .filter(|line| line.contains("import.ron") && line.contains("default settings"))
            .count()
    };
    assert_eq!(settings_lines(&clips), 1);
    assert!(clips.reload(&model));
    assert!(clips.reload(&path("models/spinner.gltf.import.ron")));
    assert_eq!(settings_lines(&clips), 1, "the same line, said once");
}

#[test]
fn an_imported_clip_s_events_come_from_the_import_settings_and_round_trip() {
    use fanalor_assets::{ClipEvent, ModelImport};
    let root = scratch_root();
    write(&root, 1.0);
    let model = path(MODEL);
    let mut settings = ModelImport::default();
    settings.events.insert(
        "Spin".to_owned(),
        vec![ClipEvent::new(2.5, "late"), ClipEvent::new(0.5, "hop")],
    );
    settings
        .events
        .insert("Missing".to_owned(), vec![ClipEvent::new(0.0, "nowhere")]);
    crate::model::write_import(&root, &model, &settings).expect("saved");
    assert_eq!(ModelImport::read(&root, &model), Ok(settings), "round trip");

    let mut clips = AnimationClips::new(root.to_path_buf());
    let spin = clips.load(&path(&format!("{MODEL}#Animation/Spin")));
    let bob = clips.load(&path(&format!("{MODEL}#Animation/Bob")));
    let names: Vec<&str> = clips
        .get(spin)
        .events
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["hop", "late"], "checked: in time order");
    assert!(clips.get(bob).events.is_empty());
    let said = clips.importer().warned[&model]
        .iter()
        .filter(|line| line.contains("`Missing`"))
        .count();
    assert_eq!(said, 1, "events for an animation it does not have");
    let named = |raw: &str| clips.importer().setting_name(&path(raw));
    let spin = Some((model.clone(), "Spin".to_owned()));
    assert_eq!(named(&format!("{MODEL}#Animation/Spin")), spin);
    assert_eq!(named(&format!("{MODEL}#Animation0")), spin, "by index");
    assert_eq!(named(&format!("{MODEL}#Animation7")), None);
    assert_eq!(named("walk.anim.ron"), None);
}
