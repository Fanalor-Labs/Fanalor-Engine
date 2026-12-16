//! The TV: its screen in the yard and the 2D mini-game it shows.

use courtyard::{TvBall, TvPaddle};
use fanalor_assets::{BuiltinMesh, MeshPath};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{
    Camera2D, CameraTarget, MeshInstance3D, Name, Pickable, PrefabPart, Sprite2D, Transform3D,
};

use super::{path, v, Build};
use crate::layout::*;

/// The TV's court, in the 2D world: far from anything else 2D.
const COURT: Vec2 = Vec2::new(100.0, 0.0);

impl Build<'_> {
    /// The TV's screen in the yard, and the 2D mini-game it shows: a court,
    /// a ball and two paddles, drawn by a `Camera2D` into its texture. Its
    /// collider, the level's, is `Pickable`: a click switches it.
    pub(super) fn tv(&mut self) {
        let named = |world: &fanalor_ecs::World, name: &str| {
            world
                .query::<Name>()
                .find(|(_, n)| n.as_str() == name)
                .map(|(entity, _)| entity)
                .unwrap_or_else(|| panic!("the level has {name}"))
        };
        let collider = named(&self.app.world, courtyard::tv::COLLIDER);
        // An override of the level's part: the model does not mark it.
        let world = &mut self.app.world;
        world.insert(collider, Pickable);
        world
            .get_mut::<PrefabPart>(collider)
            .expect("a part of the level")
            .overridden
            .insert(Pickable::NAME.to_owned());
        let face_west = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)
            * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let screen = self.entity(
            "TV Screen",
            Transform3D::from_translation(v(TV_SCREEN))
                .with_rotation(face_west)
                .with_scale(Vec3::new(1.78, 1.0, 1.0)),
        );
        self.app.world.insert(
            screen,
            MeshInstance3D {
                material: Some(path("materials/tv.material.ron")),
                ..MeshInstance3D::new(MeshPath::Builtin(BuiltinMesh::Plane))
            },
        );
        let flat = |name: &str, at: Vec2, scale: Vec2| (name.to_owned(), at, scale);
        let half = TvBall::default().half;
        let camera = self.flat2d(&flat("TV Camera", COURT, Vec2::ONE));
        let world = &mut self.app.world;
        world.insert(
            camera,
            Camera2D {
                size: half.y,
                ..Camera2D::default()
            },
        );
        world.insert(
            camera,
            CameraTarget::new(path("textures/tv.rendertexture.ron")),
        );
        let court = self.flat2d(&flat("TV Court", COURT, half * 2.0));
        self.app
            .world
            .insert(court, sprite([0.05, 0.25, 0.12, 1.0], 0));
        let line = self.flat2d(&flat("TV Line", COURT, Vec2::new(0.05, half.y * 2.0)));
        self.app.world.insert(line, sprite([0.6, 0.8, 0.6, 1.0], 1));
        let ball = self.flat2d(&flat("TV Ball", COURT, Vec2::splat(0.3)));
        let world = &mut self.app.world;
        world.insert(ball, sprite([1.0, 1.0, 0.85, 1.0], 3));
        world.insert(
            ball,
            TvBall {
                centre: COURT,
                ..TvBall::default()
            },
        );
        for (name, side) in [("TV Paddle Left", -1.0), ("TV Paddle Right", 1.0)] {
            let at = COURT + Vec2::new(side * (half.x - 0.4), 0.0);
            let paddle = self.flat2d(&flat(name, at, Vec2::new(0.15, 1.0)));
            let world = &mut self.app.world;
            world.insert(paddle, sprite([0.95, 0.95, 0.95, 1.0], 2));
            world.insert(paddle, TvPaddle::default());
        }
    }
}

/// A plain coloured 2D sprite drawn at `order` in the painter's order.
fn sprite(color: [f32; 4], order: i32) -> Sprite2D {
    Sprite2D {
        color,
        sort_order: order,
        ..Sprite2D::default()
    }
}
