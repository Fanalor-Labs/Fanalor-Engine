//! Platform layer: owns the event loop, the OS window, and the frame tick.
//!
//! Everything GPU-side lives in `fanalor-render`; this crate is the only place
//! allowed to depend on `winit`.

#![warn(missing_docs)]

pub mod app;
mod clipboard;
pub mod game;
mod graphics;
pub mod input;
pub mod lobby;
pub mod logging;
pub mod options;
mod prefab_parts;
pub mod saves;
pub mod start;
mod storage;
pub mod time;
pub mod ui;
pub mod window;

pub use app::draw::render_settings::{
    parse_render_settings, read_render_settings, AmbientOcclusionSettings, QualityLevel,
    QualityLevels, RenderSettings, DEFAULT_RENDER_SETTINGS,
};
pub use app::draw::{CameraInset3D, EditorView3D, PickRequest3D, Picked3D, Selection3D};
pub use app::headless::{Headless, HeadlessError, Screenshot, ScreenshotError};
pub use app::pointer3d::{Pointer3D, PointerEvent3D, PointerEventKind, PointerId};
pub use app::{
    parse_bus_layout, parse_sorting_layers, App, ExposureReadout, LoadStats, MergedWorld3D, Net,
    SceneChangeStatus, SceneLoad, SideWorldError, SideWorldId, SideWorldSource, StreamingStats,
    ThumbnailStats, Tick, UiFrame, DEFAULT_BUS_LAYOUT, DEFAULT_INPUT_MAP, DEFAULT_LOAD_BUDGET,
    DEFAULT_SORTING_LAYERS, NET_COUNTERS, THUMBNAIL_CACHE_DIR,
};
pub use clipboard::Clipboard;
pub use game::Game;
pub use graphics::{Graphics, GraphicsQuality};
pub use input::{
    ActionMap, ActionState, Binding, Direction, Input, MouseAxis, MouseButton, PadAxis, PadButton,
    CURSOR_OUTSIDE,
};
pub use saves::{SaveError, Saves};
pub use start::when_assets_ready;
pub use time::{Clock, Timestep};
pub use ui::EguiLayer;
pub use window::{CursorGrab, Fullscreen, GameWindow, Monitor, VideoMode, WindowConfig};

// Re-exported so downstream crates can name keys without adding their own
// `winit` dependency — the same reason `fanalor-render` re-exports `wgpu`.
pub use winit::keyboard::KeyCode;

// A game reads `Tick::contacts` and `Tick::events`, asks the world a question
// with `query`, and has to be able to name what comes back. The types belong to
// `fanalor-physics2d`; re-exporting them here means a game that only asks "am I
// standing on something" needs one dependency, not two.
// Navigation, the same way: a game asks for a path and needs no second
// dependency to hold the answer.
pub use fanalor_nav as nav;
// The network a game hosts or joins through `Tick::net`: its transports,
// channels, peers and events, named without a second dependency.
pub use fanalor_net as net;
// What the server sends its clients, and the prediction a game steps.
pub use fanalor_physics2d::{
    character, move_and_slide, query2d, rewind, CollisionEvent2D, Contact2D, JointBroken2D,
    QueryFilter, RayHit2D, Rewound2D, ShapeHit2D, Slide2D, Touch,
};
// 3D the same way: what `Tick::events_3d` and `Tick::broken_joints_3d`
// hand a game, what its 3D queries and `move_and_slide` answer, and the
// camera's arm cast. The 3D `move_and_slide` and `character` share 2D's
// names, so they are reached through `physics3d`; the suffixed types and
// `query3d` are here too.
pub use fanalor_physics3d as physics3d;
pub use fanalor_physics3d::{
    query3d, CollisionEvent3D, Contact3D, JointBroken3D, RayHit3D, Rewound3D, ShapeHit3D, Slide3D,
    SpringArm,
};
pub use fanalor_replication as replication;

// A game plays a sound through `Tick::audio` and has to be able to name what
// it hands over and what comes back. Re-exported for the reason the physics
// types above are: one dependency for a game that wants a coin to make a
// noise, not two.
pub use fanalor_audio::{
    effect, Audio, BusId, BusSettings, Buses, Clip, EffectDesc, PlayParams, VoiceId,
};
// A game spawns prefabs through `Tick::spawn` and gets back an `Instance`.
pub use fanalor_scene::{Instance, Prefab};

// The editor builds its panels with these, and must use the exact versions the
// layer above was compiled against.
pub use egui;
