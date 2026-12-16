//! A panel's size in pixels, its layout on itself and not the screen,
//! and the component through RON.

use super::*;

#[test]
fn a_one_by_half_metre_panel_at_400_is_400_by_200() {
    let picture = UiPanel3D::new(Vec2::new(1.0, 0.5))
        .with_pixels_per_metre(400.0)
        .picture()
        .expect("drawable");
    assert_eq!(picture.points, Vec2::new(400.0, 200.0));
    assert_eq!(picture.pixels, UVec2::new(400, 200));
    assert_eq!(picture.scale, 1.0);
    assert_eq!(picture.shrunk_from, None);
}

#[test]
fn more_than_2048_a_side_is_shrunk_as_a_whole() {
    let picture = UiPanel3D::new(Vec2::new(12.5, 2.5))
        .picture()
        .expect("drawable");
    // 5000 × 1000 asked: the longer side to 2048, the other in step.
    assert_eq!(picture.points, Vec2::new(5000.0, 1000.0));
    assert_eq!(picture.pixels, UVec2::new(2048, 410));
    assert!((picture.scale - 2048.0 / 5000.0).abs() < 1e-6);
    assert_eq!(picture.shrunk_from, Some(UVec2::new(5000, 1000)));
}

#[test]
fn a_size_that_draws_nothing_has_no_picture() {
    for size in [Vec2::ZERO, Vec2::new(-1.0, 1.0), Vec2::new(f32::NAN, 1.0)] {
        assert_eq!(UiPanel3D::new(size).picture(), None, "{size}");
    }
    assert_eq!(
        UiPanel3D::default().with_pixels_per_metre(0.0).picture(),
        None
    );
    assert_eq!(
        UiPanel3D::new(Vec2::splat(0.001)).picture(),
        None,
        "0.4 pixels rounds to none"
    );
}

#[test]
fn the_defaults_are_not_written_and_read_back() {
    let text = ron::to_string(&UiPanel3D::default()).expect("writes");
    assert_eq!(text, "()");
    let panel: UiPanel3D = ron::from_str("()").expect("reads");
    assert_eq!(panel, UiPanel3D::default());
    let set = UiPanel3D::new(Vec2::new(2.0, 1.0))
        .with_pixels_per_metre(200.0)
        .with_double_sided(true)
        .with_unlit(false)
        .with_alpha(SpriteAlpha3D::Mask(0.4));
    let back: UiPanel3D = ron::from_str(&ron::to_string(&set).expect("writes")).expect("reads");
    assert_eq!(back, set);
}

mod layout {
    use fanalor_ecs::{Entity, World};
    use fanalor_render::glam::{Vec2, Vec3};

    use crate::ui::{element_at, Rect, UiLayout, UiPanel3D, UiRect, UiRoot};
    use crate::{hierarchy, SceneId, Sprite2D, Transform3D};

    fn spawn(world: &mut World) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        e
    }

    /// A 1 × 0.5 m panel at 400 px/m, and a rect under it.
    fn panel_with(world: &mut World, rect: UiRect) -> (Entity, Entity) {
        let panel = spawn(world);
        world.insert(panel, Transform3D::from_translation(Vec3::ZERO));
        world.insert(panel, UiPanel3D::new(Vec2::new(1.0, 0.5)));
        let child = spawn(world);
        world.insert(child, rect);
        world.insert(child, Sprite2D::new([1.0, 0.0, 0.0, 1.0]));
        hierarchy::set_parent(world, child, panel).expect("parents");
        (panel, child)
    }

    fn panel_layout(world: &World, panel: Entity) -> UiLayout {
        let picture = world
            .get::<UiPanel3D>(panel)
            .and_then(UiPanel3D::picture)
            .expect("drawable");
        UiLayout::panel(world, panel, picture.points)
    }

    #[test]
    fn a_rect_stretched_with_10_point_margins_is_380_by_180_on_the_panel() {
        let mut world = World::new();
        let stretched = UiRect {
            anchor_min: Vec2::ZERO,
            anchor_max: Vec2::ONE,
            offset_min: Vec2::splat(10.0),
            offset_max: Vec2::splat(-10.0),
            slot: 0,
        };
        let (panel, rect) = panel_with(&mut world, stretched);
        let layout = panel_layout(&world, panel);
        assert_eq!(
            layout.rect(rect),
            Some(Rect::new(Vec2::splat(10.0), Vec2::new(390.0, 190.0)))
        );
        assert_eq!(layout.screen().size(), Vec2::new(400.0, 200.0));
        // The screen's layout, at any size, does not hold it: a panel's
        // points are its own.
        for screen in [Vec2::new(800.0, 600.0), Vec2::new(1920.0, 1080.0)] {
            assert_eq!(UiLayout::from_world(&world, screen).rect(rect), None);
        }
        assert_eq!(crate::ui::root::root_of(&world, rect), UiRoot::Panel(panel));
    }

    #[test]
    fn the_screen_never_hits_a_panels_element_and_the_panel_never_the_huds() {
        let mut world = World::new();
        let (panel, on_panel) = panel_with(
            &mut world,
            UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(100.0, 50.0)),
        );
        let hud = spawn(&mut world);
        world.insert(
            hud,
            UiRect::pinned(Vec2::ZERO, Vec2::new(200.0, 0.0), Vec2::new(100.0, 50.0)),
        );
        world.insert(hud, Sprite2D::new([0.0, 0.0, 1.0, 1.0]));
        let screen = UiLayout::from_world(&world, Vec2::new(800.0, 600.0));
        assert_eq!(element_at(&world, &screen, Vec2::new(20.0, 20.0)), None);
        assert_eq!(
            element_at(&world, &screen, Vec2::new(220.0, 20.0)),
            Some(hud)
        );
        let layout = panel_layout(&world, panel);
        assert_eq!(
            element_at(&world, &layout, Vec2::new(20.0, 20.0)),
            Some(on_panel)
        );
        assert_eq!(layout.rect(hud), None);
        // The panel's own entity is no element, a rect on it or not.
        world.insert(panel, UiRect::default());
        let screen = UiLayout::from_world(&world, Vec2::new(800.0, 600.0));
        assert_eq!(screen.rect(panel), None);
        assert_eq!(panel_layout(&world, panel).rect(panel), None);
    }

    #[test]
    fn a_panel_cuts_its_ui_off_from_the_rect_above_it() {
        let mut world = World::new();
        // A screen rect, a panel under it (an odd tree, but a file can say
        // it), and a rect under the panel anchored to its parent's corner.
        let outer = spawn(&mut world);
        world.insert(
            outer,
            UiRect::pinned(Vec2::ZERO, Vec2::splat(300.0), Vec2::splat(50.0)),
        );
        let (panel, inner) = panel_with(
            &mut world,
            UiRect::pinned(Vec2::ONE, Vec2::ZERO, Vec2::new(40.0, 20.0)),
        );
        hierarchy::set_parent(&mut world, panel, outer).expect("parents");
        let layout = panel_layout(&world, panel);
        // Pinned to the panel's bottom-right, not the outer rect's.
        assert_eq!(
            layout.rect(inner),
            Some(Rect::new(Vec2::new(360.0, 180.0), Vec2::new(400.0, 200.0)))
        );
        let screen = UiLayout::from_world(&world, Vec2::new(800.0, 600.0));
        assert!(screen.rect(outer).is_some());
        assert_eq!(screen.rect(inner), None);
    }
}
