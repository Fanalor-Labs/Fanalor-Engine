//! How a model is read for its clips: under the caps it is given, and
//! with a broken settings file said once, not on every read.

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
