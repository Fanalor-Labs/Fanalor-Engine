//! Scene components and the geometry they turn into.
//!
//! Sits between `fanalor-ecs`, which knows nothing about rendering, and
//! `fanalor-render`, which knows nothing about entities. Dependencies point
//! down into both and never back up.

#![warn(missing_docs)]

pub mod animation;
pub mod animator;
pub mod audio_listener;
pub mod audio_source;
pub mod batch;
pub mod body;
pub mod body3d;
pub mod camera;
pub mod camera3d;
pub mod camera_rig;
pub mod character;
pub mod character3d;
pub mod collider;
pub mod collider3d;
pub mod curve;
pub mod decal3d;
pub mod directional_light3d;
pub mod draw3d;
pub mod edit;
pub mod environment3d;
pub mod filter;
pub mod floor_angle;
pub mod format;
pub mod global_light;
pub mod gradient;
pub mod hierarchy;
pub mod ik3d;
pub mod interpolate;
pub mod interpolated_pose;
pub mod joint;
pub mod joint3d;
pub mod keyframes;
pub mod lag_compensated;
pub mod light;
mod light3d;
pub mod light_shadows3d;
pub mod light_units;
pub mod lighting3d;
pub mod line2d;
pub mod locale;
pub mod material;
pub mod mesh_instance3d;
pub mod mesh_ray;
pub mod model;
pub mod name;
pub mod one_way;
pub mod parallax;
pub mod particles;
pub mod particles3d;
pub mod persistent;
pub mod physics_interpolation;
pub mod pick;
mod pickable;
pub mod point_light3d;
pub mod polygon2d;
pub mod post;
pub mod prefab;
pub mod query_filter;
pub mod ragdoll3d;
pub mod replicated;
pub mod ron_store;
pub mod scene_id;
pub mod shadow_caster;
pub mod shadows3d;
pub mod skeleton;
pub mod skin3d;
pub mod skinned;
pub mod sleep_params;
pub mod sorting;
pub mod spot_light3d;
pub mod sprite;
pub mod sprite3d;
pub mod sprite_material;
pub mod streaming_anchor;
pub mod text;
pub mod tilemap;
pub mod timer;
pub mod touch;
pub mod trail2d;
pub mod transform;
pub mod transform3d;
pub mod triangulate;
pub mod tween;
pub mod ui;
pub mod world_regions;

pub use animation::SpriteAnimation;
pub use animator::{Animator, StateMachine, StateMachines};
pub use audio_listener::AudioListener;
pub use audio_source::AudioSource;
pub use batch::{GpuEmitterDraw, MeshVertex, SpriteBatch, SpriteRange, Surface, TriangleMesh};
pub use body::{BodyType, RigidBody2D};
pub use body3d::{BodyMass3D, RigidBody3D};
pub use camera::{Camera2D, CameraTarget, Viewport};
pub use camera3d::{Camera3D, CameraClear, Projection3D};
pub use camera_rig::{
    CameraFollow2D, CameraFollow3D, CameraShake, FollowBounds, FollowMode3D, FollowZoom,
    LookActions,
};
pub use character::{CharacterBody2D, CharacterContact2D};
pub use character3d::{CharacterBody3D, CharacterContact3D};
pub use collider::{Collider2D, ConvexPolygon, PolygonError, WorldShape};
pub use collider3d::{Collider3D, ColliderShape3D};
pub use curve::{Curve, CurveKey};
pub use decal3d::{Decal3D, DecalMark3D};
pub use directional_light3d::DirectionalLight3D;
pub use draw3d::{Draw3D, DrawList3D};
pub use environment3d::{Ambient3D, Background3D, Environment3D, Fog3D};
pub use filter::{CollisionLayers, Sensor};
pub use format::{ComponentRegistry, ReplicateError, ReplicatedComponent, SceneError};
pub use global_light::GlobalLight2D;
pub use gradient::{Gradient, GradientKey};
pub use hierarchy::{Parent, WorldTransforms2D, WorldTransforms3D};
pub use ik3d::{LookAt3D, TwoBoneIk3D};
pub use interpolate::Interpolate;
pub use interpolated_pose::InterpolatedPose;
pub use joint::{
    AngleLimit, Joint2D, JointImpulses2D, JointKind2D, LinearMotor, Motor, RestSpring, Spring,
    TranslationLimit,
};
pub use joint3d::{Joint3D, JointImpulses3D, JointKind3D};
pub use keyframes::{
    AnimationClip, AnimationClips, AnimationPlayer, ClipEvent, ClipEventFired, ClipSound,
};
pub use lag_compensated::LagCompensated;
pub use light::{LightCone, LightShadows, PointLight2D};
pub use light_shadows3d::LightShadows3D;
pub use light_units::{LightUnits, Photometric};
pub use line2d::{Line2D, LineCap, LineJoint, LineTexture};
pub use locale::Locale;
pub use material::PhysicsMaterial;
pub use mesh_instance3d::MeshInstance3D;
pub use name::Name;
pub use one_way::OneWay;
pub use parallax::Parallax;
pub use particles::ParticleEmitter2D;
pub use particles3d::ParticleEmitter3D;
pub use persistent::Persistent;
pub use physics_interpolation::reset_interpolation;
pub use pickable::Pickable;
pub use point_light3d::PointLight3D;
pub use polygon2d::Polygon2D;
pub use post::PostProcess;
pub use prefab::{Instance, Placement, Prefab, PrefabInstance, PrefabPart, Prefabs};
pub use query_filter::QueryFilter;
pub use ragdoll3d::{Ragdoll3D, RagdollBone3D, RagdollLink3D, RagdollPart3D};
pub use replicated::Replicated;
pub use scene_id::{SceneId, UnknownComponents};
pub use shadow_caster::{CasterShape, ShadowCaster2D};
pub use shadows3d::Shadows3D;
pub use skeleton::{Bone2D, Skeleton2D, TwoBoneIk2D};
pub use skin3d::Skin3D;
pub use skinned::SkinnedSprite;
pub use sleep_params::SleepParams;
pub use sorting::SortingLayers;
pub use spot_light3d::SpotLight3D;
pub use sprite::{draw_key, Sprite2D};
pub use sprite3d::{Billboard3D, Sprite3D, SpriteAlpha3D};
pub use sprite_material::SpriteMaterial;
pub use streaming_anchor::StreamingAnchor;
pub use text::{Align, Text, TextSize};
pub use tilemap::{Tile, TileMeshCache, Tilemap};
pub use timer::{TimerId, Timers};
pub use touch::Touch;
pub use trail2d::Trail2D;
pub use transform::Transform2D;
pub use transform3d::wire::Transform3DWire;
pub use transform3d::Transform3D;
pub use tween::{TweenId, Tweens};
pub use ui::{
    PanelPicture, UiButton, UiControls, UiDropdown, UiFollow, UiHidden, UiHiddenText, UiLayout,
    UiOwnStyle, UiPanel3D, UiRect, UiRoot, UiScaling, UiScroll, UiSecretCopy, UiSlice, UiSlider,
    UiSliderPart, UiStack, UiTab, UiTabs, UiTextField, UiTheme, UiToggle, UiTooltip,
};
pub use world_regions::{Region, WorldRegions, WorldRegionsError};
