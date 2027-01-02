//! Event loop driver.

mod animation;
mod audio;
mod builder;
mod bus_layout;
mod camera_rig;
mod clip_events;
mod closing;
mod cursor;
mod device_lost;
pub(crate) mod draw;
mod framing;
mod game_input;
mod game_pointer;
mod game_screen;
mod gamepads;
mod gpu_particles;
mod handler;
pub mod headless;
mod hud_screen;
mod ik3d;
mod ime;
mod input_map;
mod loading;
mod measure_text;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod net_counters;
#[cfg(not(target_arch = "wasm32"))]
mod off_screen;
mod open;
#[cfg(not(target_arch = "wasm32"))]
mod pacer;
mod particles;
mod pending_physics;
pub(crate) mod pointer3d;
mod pose_interpolation;
mod prefab_sync;
mod quality;
mod quit;
mod ragdolls;
mod recovery;
mod reload;
mod restyle;
mod scene_draws;
mod scenes;
mod side_world;
mod simulation;
mod simulation_controls;
mod skinned_meshes;
mod solid_meshes;
mod sorting_layers;
mod spawning;
mod startup;
mod thumbnails;
mod tick;
mod tick_audio;
mod tick_controls;
mod tick_decals;
mod tick_lag;
pub mod tick_net;
mod tick_replication;
mod tick_theme;
mod tick_time;
mod ui_frame;
mod ui_input;
mod ui_scaling;
mod ui_touch;
mod ui_views;
mod update;
#[cfg(target_arch = "wasm32")]
mod web;
mod window_requests;
mod window_seam;

#[cfg(not(target_arch = "wasm32"))]
use native as platform;
#[cfg(target_arch = "wasm32")]
use web as platform;

use std::path::PathBuf;
use std::sync::Arc;

use fanalor_assets::{AssetPath, AssetWatcher, Atlases, Clips, Fonts, Textures};
use fanalor_audio::Audio;
use fanalor_ecs::{Entity, World};
use fanalor_physics2d::PhysicsWorld2D;
use fanalor_physics3d::PhysicsWorld3D;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_render::{LineBatch, RenderTarget, Renderer};
use fanalor_scene::{ComponentRegistry, Prefabs};
use winit::window::Window;

use crate::app::audio::SceneAudio;
use crate::app::framing::SceneFraming;
use crate::app::simulation::Simulation;
use crate::app::thumbnails::Thumbnails;
use crate::app::tick::TickFn;
use crate::input::{ActionMap, Input};
use crate::time::Clock;
use crate::ui::{EguiLayer, TextureId};
use crate::window::WindowConfig;
pub use bus_layout::{parse_bus_layout, DEFAULT_BUS_LAYOUT};
pub use draw::thumbnails::{ThumbnailStats, CACHE_DIR as THUMBNAIL_CACHE_DIR};
pub use draw::world3d::ExposureReadout;
pub use input_map::DEFAULT_INPUT_MAP;
pub use loading::{LoadStats, SceneChangeStatus, StreamingStats, DEFAULT_LOAD_BUDGET};
pub use net_counters::NET_COUNTERS;
pub use scenes::SceneLoad;
pub use side_world::{MergedWorld3D, SideWorldError, SideWorldId, SideWorldSource};
pub use sorting_layers::{parse_sorting_layers, DEFAULT_SORTING_LAYERS};
pub use tick::Tick;
pub use tick_audio::TickAudio;
pub use tick_net::Net;
pub use ui_frame::UiFrame;

type UiFn = Box<dyn FnMut(&mut egui::Ui, &mut UiFrame<'_>)>;

/// The application: the window, the world and the frame loop that runs
/// the game's callbacks each frame.
#[derive(Default)]
pub struct App {
    config: WindowConfig,
    /// Where [`AssetPath`]s resolve from, when the caller has an opinion.
    ///
    /// `None` means [`fanalor_assets::default_root`] decides at `resumed` time.
    /// A game that ships its assets somewhere unusual sets this; the editor
    /// does not need to.
    ///
    /// [`AssetPath`]: fanalor_assets::AssetPath
    asset_root: Option<PathBuf>,
    /// Whether to watch the asset root and reload textures as files change.
    ///
    /// Off by default. A shipped game has no reason to watch its own assets,
    /// and none of Unity, Unreal, Godot or Bevy leaves this on in a build.
    hot_reload: bool,
    // All of these stay `None` until the event loop resumes and hands us a
    // window; none of them can be built without a surface.
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    textures: Option<Textures>,
    atlases: Option<Atlases>,
    /// The materials sprites and tile layers name.
    pub(crate) materials: Option<fanalor_assets::Materials>,
    /// The pipelines and uniforms they draw with; made with the first one.
    material_bank: Option<fanalor_render::material::MaterialBank>,
    /// The scene and picture targets of the screen's cameras, when a frame
    /// draws several: split screen, a pixel-perfect view.
    camera_pool: Vec<(fanalor_render::RenderTarget, fanalor_render::RenderTarget)>,
    /// How images are filtered: the project's choice, nearest for pixel art.
    texture_filter: fanalor_render::Filter,
    /// Sprites' traced outlines, for shadow casters shaped by their sprite.
    /// `None` until `resumed`, for the root, like the stores around it.
    silhouettes: Option<fanalor_assets::Silhouettes>,
    /// Faces and their glyph atlases. `None` until `resumed`, for the root,
    /// like `clips`.
    fonts: Option<Fonts>,
    /// The shapes of the images a measured text's icons name, for the ones
    /// no device holds.
    icon_shapes: fanalor_scene::text::icons::IconShapes,
    /// Decoded sounds. `None` until `resumed`, like the stores above — not
    /// because a clip needs a device, but because it needs the asset root,
    /// and that is resolved when the window is.
    clips: Option<Clips>,
    watcher: Option<AssetWatcher>,
    egui: Option<EguiLayer>,
    scene_target: Option<RenderTarget>,
    /// The scene after the post pass, which is what the viewport panel
    /// shows; the editor overlay is drawn over it, ungraded.
    post_target: Option<RenderTarget>,
    viewport: Option<TextureId>,
    /// The egui id of every loaded texture, so a panel can draw one.
    ///
    /// Filled before each layout rather than on demand: the layout callback
    /// runs inside `EguiLayer::prepare`, which holds the layer mutably.
    thumbnails: Thumbnails,
    /// Size the UI last asked the scene to be rendered at.
    requested_size: (u32, u32),
    ui: Option<UiFn>,
    /// The game's per-frame tick, run before the frame's physics steps.
    update: Option<TickFn>,
    /// The game's fixed tick, run before each physics step.
    fixed_update: Option<TickFn>,
    /// The game's late tick, run after the frame's pose blend and before 3D
    /// IK and the camera rigs.
    late_update: Option<TickFn>,
    /// Collision events and broken joints the per-frame tick has not been
    /// handed yet.
    pending_physics: pending_physics::PendingPhysics,
    clock: Clock,
    /// Seconds since the loop started, simulating or not: the clock animated
    /// tiles are drawn by, so water moves in the editor too, as in Godot.
    elapsed: f64,
    input: Input,
    /// The project's sorting layers, back to front.
    sorting_layers: fanalor_scene::SortingLayers,
    /// Whether `sorting_layers` came from `with_sorting_layers`, which the
    /// conventional file must not then overwrite.
    sorting_layers_from_code: bool,
    /// The game's controls: hover, press, focus, and this frame's clicks,
    /// changes and submissions.
    ui_controls: fanalor_scene::UiControls,
    /// What the window was told of its input method: on while a text field
    /// is focused.
    ime: ime::Ime,
    /// Properties moving to values over time, started from the ticks.
    pub(crate) tweens: fanalor_scene::Tweens,
    /// Moments to come, asked for from the ticks.
    pub(crate) timers: fanalor_scene::Timers,
    /// The language the game starts in, before the locale is opened; empty
    /// for English.
    language: String,
    /// The current language and its strings.
    pub(crate) locale: fanalor_scene::Locale,
    /// The screen a windowless run lays its UI out on, in points, if it
    /// has one: what lets a headless test press its controls.
    headless_screen: Option<fanalor_render::glam::Vec2>,
    /// The game's save slots, in its per-user folder.
    saves: crate::saves::Saves,
    /// Scene changes and additive loads the ticks asked for, and what each
    /// additive load brought.
    scenes: scenes::Scenes,
    /// Gamepads, once `resumed` has connected to the platform's API.
    gamepads: Option<gamepads::Gamepads>,
    /// The game's named actions, re-evaluated into `input` every frame.
    actions: ActionMap,
    /// The actions as the game ships them — its map file, or the map handed
    /// to `with_actions` — before the player's own controls are laid over:
    /// what a rebound control is saved as a difference from.
    default_actions: ActionMap,
    /// The map file named by `with_input_map`; `None` reads the convention.
    input_map_path: Option<AssetPath>,
    /// Whether `actions` was handed in by `with_actions`, which the
    /// conventional file must not then overwrite.
    actions_from_code: bool,
    /// Whether frames simulate, and the one-off steps and resets a UI asks for.
    simulation: Simulation,
    /// The game's network session, received before the ticks and flushed
    /// after them.
    net: tick_net::Net,
    /// The system has taken the window's surface back: the app is not on
    /// the screen (`app/off_screen.rs`).
    off_screen: bool,
    /// The output device, or a silent stand-in when there is none.
    ///
    /// Not an `Option`: [`Audio::silent`] already is the "no device" case, and
    /// wrapping it would mean every caller answering the same question twice.
    /// `App::default` therefore needs no sound card, which is what keeps every
    /// test below headless.
    audio: Audio,
    /// Which of the scene's own sources are sounding, and from where.
    scene_audio: SceneAudio,
    /// Points the frame at the scene's camera when there is no UI.
    ///
    /// Unused on the editor's path: there the viewport panel decides which
    /// camera the frame is drawn through, because it has an editor camera to
    /// choose between and a place to say so.
    framing: SceneFraming,
    /// The simulation: its fixed clock, its tuning, and the contact impulses
    /// that have to survive from one step to the next.
    physics_world: PhysicsWorld2D,
    /// World gravity, in world units per second squared.
    ///
    /// Negative y is down, matching the scene's axes. A game that wants
    /// top-down movement sets this to zero rather than reaching for a flag.
    pub gravity: Vec2,
    /// The 3D simulation: its tuning, each collider's geometry and the
    /// impulses warm starting reads. It steps in the same fixed tick as the
    /// 2D one, after it, and only while the world holds a 3D body.
    physics_world_3d: PhysicsWorld3D,
    /// How far the 3D colliders' writes were read for new mesh ones, whose
    /// models are then loaded; see `app/solid_meshes.rs`.
    mesh_colliders: fanalor_ecs::ChangeCursor,
    /// The 3D world's gravity, in metres per second squared; y is up.
    pub gravity_3d: Vec3,
    /// Whether bodies, characters and `InterpolatedPose` entities are drawn
    /// between their last two ticks: `default.render.ron`'s
    /// `physics_interpolation`, off by default.
    physics_interpolation: bool,
    /// What `set_physics_interpolation` chose, if it was called: what
    /// stands while the file does not name the field.
    physics_interpolation_from_code: Option<bool>,
    /// The quality 3D is drawn at, as the game's ticks set it.
    graphics: crate::graphics::Graphics,
    /// How many decals the game's ticks have stand at once:
    /// `default.render.ron`'s `decal_limit`.
    decal_limit: tick_decals::DecalLimit,
    /// How the UI shrinks on a small screen: `default.render.ron`'s
    /// `ui_scaling`, else what `set_ui_scaling` chose, else the engine's.
    ui_scaling: fanalor_scene::UiScaling,
    /// What `set_ui_scaling` chose, if it was called.
    ui_scaling_from_code: Option<fanalor_scene::UiScaling>,
    /// This frame's HUD screen and scale, set once with the game's screen
    /// (`set_game_screen`): what the controls hit-test and the HUD is
    /// drawn at.
    hud: hud_screen::HudScreen,
    /// Overlay segments, emptied and rebuilt by the UI every frame.
    lines: LineBatch,
    /// Tilemap chunks kept from one frame's sprite batch to the next.
    tile_meshes: fanalor_scene::TileMeshCache,
    /// The world's sprite batch, kept so each frame refills its buffers
    /// instead of allocating them.
    frame_batch: fanalor_scene::SpriteBatch,
    /// The GPU buffers the world's batch is written into, kept and grown
    /// rather than made afresh each frame (stage 108).
    batch_buffers: fanalor_render::MeshBuffers,
    /// The renderer's half of every emitter simulated on the GPU.
    gpu_rings: gpu_particles::GpuParticleRings,
    /// The renderer's half of every skinned sprite.
    skinned_meshes: skinned_meshes::SkinnedMeshes,
    /// The 3D world's meshes and draw list, kept between frames.
    world3d: draw::world3d::World3D,
    /// Worlds drawn on their own: previews and the scene around a prefab
    /// edited in context; see `app/side_world.rs`.
    side_worlds: side_world::SideWorlds,
    /// Every file's thumbnail the asset browser asked for, and the disk
    /// cache they are kept in; see `app/draw/thumbnails.rs`.
    asset_thumbnails: draw::thumbnails::AssetThumbnails,
    /// The scene. Populate it before calling [`App::run`].
    pub world: World,
    /// Which components a prefab can carry: the defaults, plus whatever a
    /// game registered through [`App::with_registry`].
    pub(crate) registry: ComponentRegistry,
    /// Prefabs, made on first use — see [`spawning::prefab_store`].
    prefabs: Option<Prefabs>,
    /// Property-animation clips, made on first use like the prefabs.
    animation_clips: Option<fanalor_scene::AnimationClips>,
    /// Animation state machines, made on first use like the clips.
    state_machines: Option<fanalor_scene::StateMachines>,
    /// What the frame's clips fired, for the next tick; see
    /// `app/clip_events.rs`.
    clip_events: clip_events::ClipEvents,
    /// The pointers over the 3D world, and what they gave this frame;
    /// see `app/pointer3d.rs`.
    pointer_3d: pointer3d::Pointer3D,
    pointer_events_3d: Vec<pointer3d::PointerEvent3D>,
    /// The frame's pointers, sampled before the HUD's controls update.
    pointer_samples_3d: Vec<pointer3d::Sample>,
    /// The frame's pointers on UI panels in the world, and which pointer
    /// holds each; see `app/pointer3d/panels.rs`.
    panel_pointers: pointer3d::PanelPointers,
    /// What the last frame's 3D IK wrote, to put back, and the problems it
    /// has said; see `app/ik3d.rs`.
    ik3d: fanalor_scene::ik3d::Ik3D,
    /// Where each animated ragdoll's joints were last frame, and the
    /// problems said; see `app/ragdolls.rs`.
    ragdolls: fanalor_scene::ragdoll3d::Ragdolls3D,
    /// Entities a tick spawned whose asset handles the loop has not resolved
    /// yet. Emptied right after every tick.
    spawned: Vec<Entity>,
    /// Actions a tool holds down for some frames — the editor bridge's input.
    held_actions: crate::input::HeldActions,
    /// The title and close the UI asked for this frame.
    window_requests: window_requests::WindowRequests,
    /// Whether the game asked to quit (`tick.quit()`); see `app/quit.rs`.
    quit: quit::QuitRequest,
    /// The game's last frame, as its window closes; see `app/closing.rs`.
    closing: closing::Closing,
    /// What a tick and the text fields copy to: in memory until there is a
    /// window, whose system's it then is; see `clipboard.rs`.
    clipboard: crate::clipboard::Clipboard,
    /// The window as the game's ticks see it, and what they asked of it.
    game_window: crate::window::GameWindow,
    /// The editor's game view: the playing game's screen, where the mouse's
    /// buttons and wheel are the game's though egui takes them; see
    /// `app/game_pointer.rs` and `app/game_screen.rs`.
    game_pointer: game_pointer::GamePointer,
    /// The renderer a browser is still building, and the page's gesture;
    /// see `app/web.rs`.
    #[cfg(target_arch = "wasm32")]
    web: web::WebState,
    /// Run when the GPU device is lost; see `app/device_lost.rs`.
    device_lost: Option<device_lost::LostHook>,
    /// Making the device again after a loss; see `app/recovery.rs`.
    recovery: recovery::Recovery,
    /// When the next frame that draws nothing is due; see `app/pacer.rs`.
    #[cfg(not(target_arch = "wasm32"))]
    pacer: pacer::Pacer,
    /// The game's own code, run after the tick hooks in each turn: one
    /// handed to `with_game`, or the one an editor's Play put in.
    ///
    /// **The last field, so dropped last**: a game from a library keeps the
    /// library loaded while it lives, and the world's storages, the side
    /// worlds, the prefab store's registry and the replication's component
    /// names may all hold the library's code. Dropped first, a closed
    /// library's last game would unload it under them.
    game: Option<crate::game::Running>,
}
