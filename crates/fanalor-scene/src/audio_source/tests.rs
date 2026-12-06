use super::*;
use fanalor_testkit::scratch_root;

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a valid asset path")
}

#[test]
fn a_default_source_plays_nothing_at_full_volume() {
    let source = AudioSource::default();
    assert_eq!(source.clip, None);
    assert_eq!(source.volume, 1.0);
    assert_eq!(source.pitch, 1.0);
    assert!(!source.looping);
    assert!(!source.play_on_spawn);
}

#[test]
fn the_params_carry_what_the_author_set() {
    let source = AudioSource {
        volume: 0.5,
        pitch: 2.0,
        looping: true,
        ..Default::default()
    };

    let params = source.params(&mut Buses::default());

    assert_eq!(params.volume, 0.5);
    assert_eq!(params.pitch, 2.0);
    assert!(params.looping);
    assert_eq!(params.pan, 0.0, "the pan is the frame's, not the author's");
}

#[test]
fn setting_a_clip_resolves_a_handle() {
    let root = scratch_root();
    let mut clips = Clips::new(&root);
    let mut source = AudioSource::default();

    source.set_clip(Some(path("coin.wav")), &mut clips);

    assert_eq!(source.clip, Some(path("coin.wav")));
    assert!(source.clip_handle.is_some(), "even a missing file resolves");
}

#[test]
fn clearing_a_clip_clears_the_handle_with_it() {
    // A handle left behind would keep playing a sound the author removed.
    let root = scratch_root();
    let mut clips = Clips::new(&root);
    let mut source = AudioSource::default();
    source.set_clip(Some(path("coin.wav")), &mut clips);

    source.set_clip(None, &mut clips);

    assert_eq!(source.clip, None);
    assert_eq!(source.clip_handle, None);
}

#[test]
fn a_source_round_trips_through_ron() {
    let source = AudioSource {
        clip: Some(path("sfx/coin.wav")),
        volume: 0.25,
        looping: true,
        range: 4.0,
        ..Default::default()
    };

    let text = ron::to_string(&source).expect("serializes");
    let back: AudioSource = ron::from_str(&text).expect("deserializes");

    assert_eq!(back, source);
}

#[test]
fn the_handle_is_never_written_to_the_file() {
    // It addresses a slot in this session's store. A file carrying one
    // would resolve to a different sound — or to nothing — on the next run.
    let root = scratch_root();
    let mut clips = Clips::new(&root);
    let mut source = AudioSource::default();
    source.set_clip(Some(path("coin.wav")), &mut clips);

    let text = ron::to_string(&source).expect("serializes");

    assert!(!text.contains("clip_handle"), "got {text}");
    let back: AudioSource = ron::from_str(&text).expect("deserializes");
    assert_eq!(back.clip_handle, None);
}

#[test]
fn a_file_written_before_a_field_existed_still_loads_at_full_volume() {
    // The reason `volume` and `pitch` default to one rather than to
    // `f32::default()`: a scene saved by an older build must not go silent
    // or freeze on its first frame.
    let older = r#"(clip: Some(Path("sfx/coin.wav")))"#;

    let source: AudioSource = ron::from_str(older).expect("an older scene still loads");

    assert_eq!(source.volume, 1.0);
    assert_eq!(source.pitch, 1.0);
    assert_eq!(source.range, DEFAULT_RANGE);
    assert_eq!(source.bus, "", "and plays on the master");
}

#[test]
fn the_bus_is_resolved_by_name() {
    let mut buses = Buses::default();
    let source = AudioSource {
        bus: "Music".to_owned(),
        ..Default::default()
    };

    assert_eq!(
        source.params(&mut buses).bus,
        buses.find("music").expect("default")
    );
}

#[test]
fn a_source_on_the_master_writes_no_bus_to_the_file() {
    // Keeps scenes written before buses byte-identical on their next save.
    let text = ron::to_string(&AudioSource::default()).expect("serializes");
    assert!(!text.contains("bus"), "got {text}");
}
