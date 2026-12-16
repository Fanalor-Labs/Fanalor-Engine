//! The draw list over UI panels: each panel with a texture a quad of its
//! size through that texture, as a sprite's; none without one.

use std::collections::HashMap;

use fanalor_assets::{Handle, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_render::render3d::{AlphaClass, View3D};
use fanalor_render::Texture;

use super::{DrawList3D, DrawSurface3D, PanelPictures3D, Stores3D};
use crate::{SceneId, SpriteAlpha3D, Transform3D, UiPanel3D};

impl PanelPictures3D for HashMap<Entity, Handle<Texture>> {
    fn picture(&self, panel: Entity) -> Option<Handle<Texture>> {
        self.get(&panel).copied()
    }
}

fn panel(world: &mut World, at: Vec3, panel: UiPanel3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    world.insert(e, panel);
    e
}

fn rebuild(world: &World, pictures: &HashMap<Entity, Handle<Texture>>) -> DrawList3D {
    let mut meshes = Meshes::new();
    let mut list = DrawList3D::default();
    let view = View3D::perspective(
        Affine3A::IDENTITY,
        std::f32::consts::FRAC_PI_2,
        1.0,
        0.1,
        None,
    );
    list.rebuild_from(
        world,
        &view,
        Stores3D {
            panels: Some(pictures),
            ..Stores3D::new(&mut meshes, None)
        },
        None,
    );
    list
}

#[test]
fn a_panel_is_a_quad_of_its_size_through_its_texture_blended_and_unlit() {
    let mut world = World::new();
    let shown = panel(
        &mut world,
        Vec3::new(0.0, 0.0, -3.0),
        UiPanel3D::new(Vec2::new(2.0, 0.5)),
    );
    let texture = Handle::forge(9, 0);
    let list = rebuild(&world, &HashMap::from([(shown, texture)]));
    assert_eq!(list.draws.len(), 1, "{:?}", list.draws);
    let draw = &list.draws[0];
    let DrawSurface3D::Sprite(surface) = draw.material else {
        panic!("a sprite surface: {:?}", draw.material);
    };
    assert_eq!(surface.texture, Some(texture));
    assert_eq!(surface.alpha_class(), AlphaClass::Blend);
    assert!(surface.standard().unlit);
    assert!(!surface.double_sided);
    assert_eq!(list.entities, vec![shown]);
    // Its model spans the panel: 2 m right, 0.5 m up, facing +Z.
    let row = list.instances[0].model;
    let (right, up) = (
        Vec3::new(row[0][0], row[1][0], row[2][0]),
        -Vec3::new(row[0][2], row[1][2], row[2][2]),
    );
    assert!(
        (right - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5,
        "{right}"
    );
    assert!((up - Vec3::new(0.0, 0.5, 0.0)).length() < 1e-5, "{up}");
}

#[test]
fn a_panel_with_no_texture_or_no_store_is_not_drawn_and_its_modes_are_its_own() {
    let mut world = World::new();
    let lit = panel(
        &mut world,
        Vec3::new(0.0, 0.0, -3.0),
        UiPanel3D::default()
            .with_unlit(false)
            .with_double_sided(true)
            .with_alpha(SpriteAlpha3D::Mask(0.5)),
    );
    let unseen = panel(&mut world, Vec3::new(1.0, 0.0, -3.0), UiPanel3D::default());
    let list = rebuild(&world, &HashMap::from([(lit, Handle::forge(4, 0))]));
    assert_eq!(list.entities, vec![lit], "{unseen:?} has no texture");
    let DrawSurface3D::Sprite(surface) = list.draws[0].material else {
        panic!("a sprite surface");
    };
    assert!(!surface.standard().unlit);
    assert!(surface.double_sided);
    assert_eq!(surface.alpha_class(), AlphaClass::Mask);
    let mut meshes = Meshes::new();
    let mut none = DrawList3D::default();
    none.rebuild_from(
        &world,
        &View3D::perspective(Affine3A::IDENTITY, 1.5, 1.0, 0.1, None),
        Stores3D::new(&mut meshes, None),
        None,
    );
    assert!(none.is_empty());
}
