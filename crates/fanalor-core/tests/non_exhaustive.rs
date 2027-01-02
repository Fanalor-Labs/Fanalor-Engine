//! The settings a 0.6.x patch may grow are `#[non_exhaustive]` (stage
//! 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md): built
//! here, outside their crates, the only ways a game can — a constructor
//! and its `with_…` setters, or `Default` changed field by field. A field a
//! patch adds takes its default in every one of these, which is the point.
//! That a struct literal no longer compiles is pinned by each type's
//! `compile_fail` doctest.

use fanalor_core::options::{OptionsConfig, Settings, VERSION};
use fanalor_core::{Fullscreen, GraphicsQuality, RenderSettings, WindowConfig};

#[test]
fn a_window_config_is_its_title_and_a_size() {
    let config = WindowConfig::new("Game").with_size(800, 600);
    assert_eq!(config.title, "Game");
    assert_eq!((config.width, config.height), (800, 600));

    // Unsized, it opens at the default 1280 × 720.
    let plain = WindowConfig::new("Game");
    assert_eq!((plain.width, plain.height), (1280, 720));
    assert_eq!(plain.with_title("Other").title, "Other");
}

#[test]
fn settings_are_their_defaults_changed_field_by_field() {
    let mut settings = Settings::default();
    settings.fullscreen = Fullscreen::Borderless;
    settings.vsync = false;
    settings.volumes.insert("music".to_owned(), 0.4);
    settings.ui_scale = Some(1.25);
    settings.quality = Some(GraphicsQuality::Low);

    assert_eq!(settings.version, VERSION);
    assert_eq!(settings.fullscreen, Fullscreen::Borderless);
    assert!(!settings.vsync);
    assert_eq!(settings.volume("music"), 0.4);
    assert_eq!(settings.ui_scale, Some(1.25));
    assert_eq!(settings.quality, Some(GraphicsQuality::Low));
    assert_eq!(settings.windowed_size, None, "the rest kept its default");
}

#[test]
fn render_settings_are_their_defaults_changed_field_by_field() {
    let mut settings = RenderSettings::default();
    settings.msaa = 4;
    settings.shadow_resolution = 1024;
    settings.quality.medium.ambient_occlusion = Some(true);
    settings.quality.low.msaa = Some(4);

    assert_eq!(settings.msaa, 4);
    assert_eq!(settings.shadow_resolution, 1024);
    assert_eq!(settings.at(GraphicsQuality::Low).msaa, 4);
    let defaults = RenderSettings::default();
    assert_eq!(settings.radiance_size, defaults.radiance_size);
    assert_eq!(
        settings.physics_interpolation,
        defaults.physics_interpolation
    );
}

#[test]
fn an_options_config_is_its_default_changed_field_by_field() {
    let mut config = OptionsConfig::default();
    config.quality = Some(true);
    assert!(config.actions.is_empty() && config.buses.is_none());
}

#[test]
fn both_solver_params_are_their_defaults_changed_field_by_field() {
    let mut flat = fanalor_physics2d::SolverParams::default();
    flat.sub_steps = 8;
    flat.continuous = false;
    assert_eq!(flat.sub_steps, 8);
    assert!(!flat.continuous);
    assert_eq!(
        flat.touching_distance,
        fanalor_physics2d::SolverParams::default().touching_distance
    );

    let mut deep = fanalor_physics3d::SolverParams::default();
    deep.sub_steps = 2;
    deep.sleep.enabled = false;
    assert_eq!(deep.sub_steps, 2);
    assert!(!deep.sleep.enabled);
    assert_eq!(
        deep.speculative_distance,
        fanalor_physics3d::SolverParams::default().speculative_distance
    );
}
