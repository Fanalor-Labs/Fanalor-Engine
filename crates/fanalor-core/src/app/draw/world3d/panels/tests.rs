//! The panel pool on a headless device: a gone panel's texture parked at
//! 1 × 1 and taken again by the next panel; a resize and a lost device
//! each drawing the picture again; a warning said again after the panel
//! was fixed and broken anew.

use fanalor_assets::{Atlases, Fonts, Textures};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_render::Renderer;
use fanalor_scene::{hierarchy, SceneId, Sprite2D, Transform3D, UiControls, UiPanel3D, UiRect};

use super::*;

/// What one frame of the pool needs.
struct Stores {
    renderer: Renderer,
    textures: Textures,
    atlases: Atlases,
    fonts: Fonts,
    controls: UiControls,
    _root: fanalor_testkit::Scratch,
}

impl Stores {
    fn new() -> Option<Self> {
        let Some(renderer) = Renderer::headless(16, 16) else {
            eprintln!("no adapter: skipping");
            return None;
        };
        let root = fanalor_testkit::scratch_root();
        let mut textures = Textures::new(
            renderer.context().device(),
            renderer.context().queue(),
            renderer.texture_layout(),
            root.path(),
        );
        textures.set_target_format(renderer.context().format());
        Some(Self {
            renderer,
            textures,
            atlases: Atlases::new(root.path().to_path_buf()),
            fonts: Fonts::new(root.path().to_path_buf()),
            controls: UiControls::default(),
            _root: root,
        })
    }

    fn frame(&mut self, panels: &mut UiPanels, world: &World) {
        panels.draw(
            world,
            &mut self.renderer,
            PanelSources {
                textures: &mut self.textures,
                atlases: &self.atlases,
                fonts: &mut self.fonts,
                controls: &self.controls,
            },
        );
    }

    fn size(&self, texture: Handle<Texture>) -> (u32, u32) {
        let target = self.textures.made_target(texture).expect("made");
        (target.width(), target.height())
    }
}

/// A panel of `size` metres at 400 px/m with a red rect on it.
fn panel(world: &mut World, size: Vec2) -> Entity {
    let panel = world.spawn();
    world.insert(panel, SceneId::new());
    world.insert(panel, Transform3D::from_translation(Vec3::ZERO));
    world.insert(panel, UiPanel3D::new(size));
    let rect = world.spawn();
    world.insert(rect, SceneId::new());
    world.insert(rect, UiRect::stretched(10.0));
    world.insert(rect, Sprite2D::new([1.0, 0.0, 0.0, 1.0]));
    hierarchy::set_parent(world, rect, panel).expect("parented");
    panel
}

#[test]
fn a_gone_panels_texture_is_parked_small_and_taken_again() {
    let Some(mut stores) = Stores::new() else {
        return;
    };
    let mut panels = UiPanels::default();
    let mut world = World::new();
    let first = panel(&mut world, Vec2::new(1.0, 0.5));
    stores.frame(&mut panels, &world);
    let texture = panels.picture(first).expect("drawn");
    assert_eq!(stores.size(texture), (400, 200));
    assert_eq!(panels.draws(), 1);

    hierarchy::despawn_recursive(&mut world, first);
    stores.frame(&mut panels, &world);
    assert_eq!(panels.picture(first), None, "gone");
    assert_eq!(panels.spare, vec![texture], "kept");
    assert_eq!(stores.size(texture), (1, 1), "parked: no picture's memory");

    let second = panel(&mut world, Vec2::new(0.5, 0.5));
    stores.frame(&mut panels, &world);
    assert_eq!(panels.picture(second), Some(texture), "taken again");
    assert!(panels.spare.is_empty());
    assert_eq!(stores.size(texture), (200, 200));
    assert_eq!(panels.draws(), 2, "drawn at its new size");
}

#[test]
fn a_resize_and_a_lost_device_each_draw_it_again() {
    let Some(mut stores) = Stores::new() else {
        return;
    };
    let mut panels = UiPanels::default();
    let mut world = World::new();
    let on = panel(&mut world, Vec2::new(1.0, 0.5));
    for _ in 0..3 {
        stores.frame(&mut panels, &world);
    }
    assert_eq!(panels.draws(), 1, "still: once in 3 frames");

    // Twice the density: the same points on twice the pixels — the batch
    // scaled, and the texture made again under its handle.
    world
        .get_mut::<UiPanel3D>(on)
        .expect("the panel")
        .pixels_per_metre = 800.0;
    stores.frame(&mut panels, &world);
    let texture = panels.picture(on).expect("drawn");
    assert_eq!(stores.size(texture), (800, 400));
    assert_eq!(panels.draws(), 2, "resized: drawn again");
    stores.frame(&mut panels, &world);
    assert_eq!(panels.draws(), 2);

    // The device made again: its textures are empty, so it is not shown
    // until drawn, and drawn on the next frame.
    panels.forget_drawn();
    assert_eq!(panels.picture(on), None, "nothing to show");
    stores.frame(&mut panels, &world);
    assert_eq!(panels.draws(), 3, "drawn after a lost device");
    assert_eq!(panels.picture(on), Some(texture), "under the same handle");
}

#[test]
fn a_warning_is_said_again_once_its_panel_was_fixed() {
    let Some(mut stores) = Stores::new() else {
        return;
    };
    let mut panels = UiPanels::default();
    let mut world = World::new();
    let on = panel(&mut world, Vec2::ZERO);
    let key = (on, "no picture");
    stores.frame(&mut panels, &world);
    assert!(panels.said.contains(&key), "said");
    stores.frame(&mut panels, &world);
    assert!(panels.said.contains(&key), "still held: not said again");
    world.get_mut::<UiPanel3D>(on).expect("the panel").size = Vec2::ONE;
    stores.frame(&mut panels, &world);
    assert!(!panels.said.contains(&key), "fixed: forgotten");
    assert!(panels.picture(on).is_some());
    world.get_mut::<UiPanel3D>(on).expect("the panel").size = Vec2::ZERO;
    stores.frame(&mut panels, &world);
    assert!(panels.said.contains(&key), "broken again: said again");
    assert_eq!(panels.picture(on), None, "and not drawn");
}
