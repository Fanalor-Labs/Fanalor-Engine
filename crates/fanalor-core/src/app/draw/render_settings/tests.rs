use super::*;

#[test]
fn a_file_sets_msaa_and_a_missing_field_or_file_is_the_default() {
    assert_eq!(
        parse_render_settings("(version: 1, msaa: 1)"),
        Ok(RenderSettings {
            msaa: 1,
            ..RenderSettings::default()
        })
    );
    assert_eq!(
        parse_render_settings("(version: 1, shadow_resolution: 1024)"),
        Ok(RenderSettings {
            shadow_resolution: 1024,
            ..RenderSettings::default()
        })
    );
    assert_eq!(
        parse_render_settings("(version: 1, lamp_shadow_tiles: 0)"),
        Ok(RenderSettings {
            lamp_shadow_tiles: 0,
            ..RenderSettings::default()
        })
    );
    assert_eq!(
        parse_render_settings("(version: 1, decal_limit: 0)"),
        Ok(RenderSettings {
            decal_limit: 0,
            ..RenderSettings::default()
        })
    );
    assert_eq!(RenderSettings::default().decal_limit, 256);
    assert_eq!(RenderSettings::default().lamp_shadow_tiles, 16);
    assert_eq!(
        parse_render_settings("(version: 1, radiance_size: Some(64))"),
        Ok(RenderSettings {
            radiance_size: Some(64),
            ..RenderSettings::default()
        })
    );
    assert_eq!(
        parse_render_settings("(version: 1, light_units: Physical)"),
        Ok(RenderSettings {
            light_units: fanalor_scene::LightUnits::Physical,
            ..RenderSettings::default()
        })
    );
    assert_eq!(
        parse_render_settings("(version: 1, physics_interpolation: true)"),
        Ok(RenderSettings {
            physics_interpolation: true,
            ..RenderSettings::default()
        })
    );
    assert_eq!(
        parse_render_settings(
            "(version: 1, ui_scaling: (shorter_side: 360, min: 0.75, grow: true))"
        ),
        Ok(RenderSettings {
            ui_scaling: fanalor_scene::UiScaling {
                shorter_side: 360,
                min: 0.75,
                grow: true
            },
            ..RenderSettings::default()
        })
    );
    assert_eq!(
        parse_render_settings("(version: 1)"),
        Ok(RenderSettings::default())
    );
    assert_eq!(
        RenderSettings::default().ui_scaling.shorter_side,
        fanalor_scene::UiScaling::DEFAULT_SHORTER_SIDE
    );
    assert!(!RenderSettings::default().physics_interpolation);
    assert_eq!(RenderSettings::default().msaa, 4);
    let root = fanalor_testkit::scratch_root();
    assert_eq!(read_render_settings(&root), RenderSettings::default());
    std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1, msaa: 1)").expect("writes");
    assert_eq!(read_render_settings(&root).msaa, 1);
}

#[test]
fn an_anisotropy_past_what_there_is_is_taken_as_the_most_there_is() {
    for (asked, taken) in [(1, 1), (4, 4), (16, 16), (0, 1), (17, 16), (4000, 16)] {
        let text = format!("(version: 1, anisotropy: {asked})");
        let settings = parse_render_settings(&text).expect("reads");
        assert_eq!(settings.anisotropy, taken, "{asked}");
    }
    assert_eq!(RenderSettings::default().anisotropy, 4);
    assert!(parse_render_settings("(version: 1, anisotropy: -1)").is_err());
}

#[test]
fn a_broken_file_is_refused_with_why() {
    for (text, why) in [
        ("(version: 2, msaa: 4)", "version"),
        ("(version: 1, msaa: 8)", "msaa 8"),
        ("(version: 1, msaa: 0)", "msaa 0"),
        ("(version: 1, mssa: 4)", "not a render settings file"),
        (
            "(version: 1, shadow_resolution: 1000)",
            "shadow_resolution 1000",
        ),
        (
            "(version: 1, shadow_resolution: 128)",
            "shadow_resolution 128",
        ),
        (
            "(version: 1, shadow_resolution: 16384)",
            "shadow_resolution 16384",
        ),
        (
            "(version: 1, lamp_shadow_tiles: 17)",
            "lamp_shadow_tiles 17",
        ),
        (
            "(version: 1, radiance_size: Some(100))",
            "radiance_size 100",
        ),
        ("(version: 1, radiance_size: Some(16))", "radiance_size 16"),
        (
            "(version: 1, light_units: Lux)",
            "not a render settings file",
        ),
        (
            "(version: 1, physics_interpolation: 1)",
            "not a render settings file",
        ),
        (
            "(version: 1, ui_scaling: (shorter: 360))",
            "not a render settings file",
        ),
        (
            "(version: 1, ui_scaling: (shorter_side: 100000))",
            "ui_scaling shorter_side 100000",
        ),
        ("(version: 1, ui_scaling: (min: 0.0))", "ui_scaling min 0"),
        (
            "(version: 1, ambient_occlusion: (radius: 0.0))",
            "ambient_occlusion radius 0",
        ),
        (
            "(version: 1, ambient_occlusion: (intensity: 5.0))",
            "ambient_occlusion intensity 5",
        ),
        (
            "(version: 1, ambient_occlusion: (size: 1.0))",
            "not a render settings file",
        ),
        ("(version: 1, ui_scaling: (min: 2.0))", "ui_scaling min 2"),
        (
            "(version: 1, radiance_size: Some(4096))",
            "radiance_size 4096",
        ),
    ] {
        let e = parse_render_settings(text).expect_err(text);
        assert!(e.contains(why), "{text}: {e}");
    }
    let root = fanalor_testkit::scratch_root();
    std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1, msaa: 3)").expect("writes");
    assert_eq!(read_render_settings(&root), RenderSettings::default());
}

#[test]
fn the_shipped_file_reads() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let text = std::fs::read_to_string(path.join(DEFAULT_RENDER_SETTINGS)).expect("it is shipped");
    assert_eq!(parse_render_settings(&text), Ok(RenderSettings::default()));
}

#[test]
fn ambient_occlusion_is_on_here_unless_the_file_says_otherwise() {
    let of = |text: &str| {
        let text = format!("(version: 1{text})");
        let settings = parse_render_settings(&text).expect("reads");
        settings.ambient_occlusion
    };
    // No browser and no phone runs this test.
    let default = of("");
    assert!(default.enabled);
    assert_eq!(default, AmbientOcclusionSettings::default());
    assert_eq!((default.radius, default.intensity), (0.5, 1.0));
    let look = default.look().expect("on");
    assert_eq!((look.radius, look.intensity), (0.5, 1.0));
    let off = of(", ambient_occlusion: (enabled: false)");
    assert_eq!(off.look(), None);
    let wide = of(", ambient_occlusion: (radius: 1.5)");
    assert!(wide.enabled, "what it leaves out is the default");
    assert_eq!((wide.radius, wide.intensity), (1.5, 1.0));
}
