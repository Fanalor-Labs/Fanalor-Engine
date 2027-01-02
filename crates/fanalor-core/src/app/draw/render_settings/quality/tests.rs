//! What each level draws of a project's settings: never more than the level
//! above it, and the project's own at the top.

use super::super::parse_render_settings;
use super::*;
use GraphicsQuality::{High, Low, Medium};

fn of(text: &str) -> RenderSettings {
    parse_render_settings(&format!("(version: 1{text})")).expect("reads")
}

/// What a level changes of `settings`, in the order of the docs' table.
fn drawn(settings: &RenderSettings, quality: GraphicsQuality) -> (u32, u32, u32, u32, u32, bool) {
    let at = settings.at(quality);
    (
        at.msaa,
        at.anisotropy,
        at.shadow_resolution,
        at.lamp_shadow_tiles,
        at.decal_limit,
        at.ambient_occlusion.enabled,
    )
}

#[test]
fn a_project_that_says_nothing_draws_as_it_did_at_the_highest() {
    let settings = of("");
    assert_eq!(settings, RenderSettings::default());
    assert_eq!(settings.at(High), settings, "not a field of it");
    assert_eq!(drawn(&settings, High), (4, 4, 2048, 16, 256, true));
    assert_eq!(drawn(&settings, Medium), (4, 4, 2048, 8, 256, false));
    assert_eq!(drawn(&settings, Low), (1, 2, 1024, 0, 64, false));
}

#[test]
fn a_lower_level_never_draws_more_than_the_project_asks() {
    let settings = of(
        ", msaa: 1, anisotropy: 1, shadow_resolution: 512, lamp_shadow_tiles: 4, \
         decal_limit: 10, ambient_occlusion: (enabled: false)",
    );
    assert_eq!(drawn(&settings, High), (1, 1, 512, 4, 10, false));
    assert_eq!(drawn(&settings, Medium), drawn(&settings, High));
    assert_eq!(drawn(&settings, Low), (1, 1, 512, 0, 10, false));
}

#[test]
fn a_project_says_what_a_level_draws_a_setting_at_a_time() {
    let settings = of(", shadow_resolution: 4096, quality: (\
         medium: (shadow_resolution: 4096, ambient_occlusion: true), \
         low: (msaa: 4, shadow_resolution: 2048))");
    assert_eq!(drawn(&settings, High), (4, 4, 4096, 16, 256, true));
    // What it leaves out is the engine's for the level.
    assert_eq!(drawn(&settings, Medium), (4, 4, 4096, 8, 256, true));
    assert_eq!(drawn(&settings, Low), (4, 2, 2048, 0, 64, false));
    assert_eq!(settings.past_the_level_above(), Vec::<String>::new());
}

#[test]
fn a_level_asking_for_more_than_the_one_above_is_drawn_as_that_one() {
    let settings = of(", msaa: 1, ambient_occlusion: (enabled: false), quality: (\
         medium: (msaa: 4, lamp_shadow_tiles: 2, ambient_occlusion: true), \
         low: (lamp_shadow_tiles: 6, decal_limit: 9000))");
    assert_eq!(drawn(&settings, Medium), (1, 4, 2048, 2, 256, false));
    assert_eq!(drawn(&settings, Low), (1, 2, 1024, 2, 256, false));
    assert_eq!(
        settings.past_the_level_above(),
        [
            "quality medium asks for more than the project's msaa: 4 (it is 1)",
            "quality medium asks for more than the project's ambient_occlusion: true (it is off)",
            "quality low asks for more than medium's lamp_shadow_tiles: 6 (it is 2)",
            "quality low asks for more than medium's decal_limit: 9000 (it is 256)",
        ]
    );
}

#[test]
fn what_a_level_leaves_alone_is_the_project_s() {
    let settings = of(", radiance_size: Some(512), physics_interpolation: false");
    for quality in GraphicsQuality::ALL {
        let at = settings.at(quality);
        assert_eq!(at.radiance_size, Some(512));
        assert!(!at.physics_interpolation);
        assert_eq!(at.ui_scaling, settings.ui_scaling);
        assert_eq!(at.light_units, settings.light_units);
    }
}

#[test]
fn a_level_no_device_draws_is_refused_by_its_name() {
    for (level, why) in [
        ("low: (msaa: 2)", "quality low: msaa 2"),
        (
            "medium: (shadow_resolution: 1000)",
            "quality medium: shadow_resolution 1000",
        ),
        (
            "low: (lamp_shadow_tiles: 99)",
            "quality low: lamp_shadow_tiles 99",
        ),
        ("high: (msaa: 1)", "high"),
        ("low: (radiance_size: 64)", "radiance_size"),
    ] {
        let text = format!("(version: 1, quality: ({level}))");
        let e = parse_render_settings(&text).expect_err(level);
        assert!(e.contains(why), "{level}: {e}");
    }
    let wild = of(", anisotropy: 16, quality: (medium: (anisotropy: 40))");
    assert_eq!(wild.at(Medium).anisotropy, 16, "within what there is");
}
