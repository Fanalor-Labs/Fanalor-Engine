//! Courtyard: a third-person walk around a walled yard — push the crates,
//! open the door on its hinge (by hand, or from the panel beside it:
//! [`door`]), climb the tower, pick up the gems, meet Mira
//! by the fountain, watch the TV play itself, and tag the other players.
//! Fanalor's 3D sample, alone or networked.
//!
//! One game value for every end of a match, as arena's is. Where the match
//! is decided — a dedicated server, a listen server, or a run alone — the
//! rules run (`authority.rs`): a player per peer from
//! [`PLAYER_PREFAB`], each tag tested where its shooter saw the world
//! (`tag.rs`, the engine's 3D lag compensation), each player moved by its
//! own input ([`walk`]), the gems taken; the physics — the crates, the door
//! — is the server's. A client predicts only its own player through the
//! same [`walk`], told when it replays so it pushes nothing twice, and
//! draws the rest as replication brings it: the players' `Transform3D`
//! and [`Player`], the crates and the door (kinematic here, `remote.rs`),
//! the gems. Each client is sent what is within [`INTEREST_RADIUS`] of its
//! player, in space: the tower's top floor is out of range of the yard
//! below.
//!
//! Every frame, on every end: the gems turn, the TV plays its 2D game, each
//! player is shown (`animate.rs`: its model turned, its animator's blend
//! tree told its speed), the camera follows this run's own player and the
//! HUD counts its gems and names the controls last played with — the
//! keys', or a touch screen's from its first finger ([`controls`]). Once
//! the clips have posed them, each player's feet are set on the ground
//! under them ([`feet`]) and its head turned to whoever is near
//! ([`gaze`]), by the engine's 3D IK. A tagged player falls as a ragdoll
//! for its stun on every end but the server ([`fall`], [`layers`]).
//! Each foot that comes down ([`steps`]) leaves a footprint that fades
//! ([`footprints`]) and, running, a puff of dust ([`dust`]); a ring lies
//! where this run's tag would land ([`aim`]). All of these are each
//! screen's own: nothing of them is sent, and a dedicated server has none.
//! Everything else is the engine's, set up in the scene: the
//! `CharacterBody3D` that pushes crates, the hinged door (`Joint3D`), the
//! `CameraFollow3D` the mouse, the stick or a finger turns (with an
//! `AudioListener` on it), the minimap camera drawing into a render texture
//! the HUD shows, Mira's `Sprite3D` billboard and her `UiFollow` name tag,
//! the TV's `Camera2D` drawing into the texture its screen shows, the sun's
//! shadows and the sky, the ground's layers, and the torch on the east
//! wall, its flicker a clip's.
//!
//! `cargo run -p courtyard` plays alone; `-- --lobby` opens the lobby
//! screen (host, find on the LAN, join by address), `-- --host` hosts at
//! once, `-- --join udp://host:7777` joins; `cargo run -p courtyard --bin
//! courtyard-server` is a dedicated server. A click holds the cursor for
//! mouse look, Escape lets it go; `E` tags; the HUD's Options button,
//! Escape with the cursor free or a pad's Start opens the options
//! ([`menu`]). On a touch screen a thumb in
//! the bottom-left corner walks (a full push runs), a finger dragged on the
//! right half looks, and a button low in it tags.

#![warn(missing_docs)]

pub mod aim;
pub mod animate;
mod authority;
mod components;
pub mod controls;
pub mod door;
pub mod dust;
pub mod fall;
pub mod feet;
pub mod follow;
pub mod footprints;
pub mod gaze;
pub mod gems;
pub mod hud;
pub mod layers;
mod lobby;
mod look;
pub mod menu;
mod pilot;
pub mod remote;
mod session;
mod start;
mod steer;
pub mod steps;
pub mod tag;
pub mod tv;
mod walk;

pub use authority::spawn_point;
pub use components::{Gem, Player, TvBall, TvPaddle};
pub use lobby::screen_config;
pub use pilot::Pilot;
pub use session::{
    advertise, host_options, lobby_config, net_config, replication_config, Session, GAME_ID,
    INTEREST_RADIUS, PROTOCOL,
};
pub use start::start;
pub use steer::{Steer, Tag};
pub use tag::{STUN_SECONDS, TAG_COOLDOWN, TAG_RANGE};
pub use walk::walk;

use fanalor_core::net::PeerId;
use fanalor_core::options::Settings;
use fanalor_core::replication::{Pass, Prediction};
use fanalor_core::{Game, Net, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::ComponentRegistry;

/// The first scene, under the game's asset root.
pub const FIRST_SCENE: &str = "scenes/main.ron";

/// The prefab every player is spawned from: its capsule and its model,
/// whose `Walk` and `Run` clips sound its footsteps
/// (`models/character.gltf.import.ron`).
pub const PLAYER_PREFAB: &str = "prefabs/player.prefab.ron";

/// Where players start, their capsules' centres, by peer number: the
/// first — the player alone, or a listen server's host — in the middle of
/// the yard's south side, facing north; the rest beside it.
pub const SPAWN_POINTS: [Vec3; 4] = [
    Vec3::new(0.0, 0.9, 8.0),
    Vec3::new(2.0, 0.9, 8.0),
    Vec3::new(-2.0, 0.9, 8.0),
    Vec3::new(0.0, 0.9, 10.0),
];

/// The game. Made afresh for every play in the editor; what it keeps
/// between ticks of the match is on the entities.
#[derive(Default)]
pub struct Courtyard {
    session: Session,
    /// What the feet changed last frame, put back before they are placed
    /// again.
    feet: feet::Feet,
    pilot: Pilot,
    prediction: Prediction<Steer>,
    /// The ticks this run's player has held the tag, wrapping: each tag's
    /// number.
    held: u16,
    screen: lobby::Screen,
    /// The options, when they are over the game.
    menu: menu::Menu,
    bot: lobby::Bot,
    /// The TV was clicked off: its game stands still until clicked again.
    tv_off: bool,
    /// The ragdolls switched on last frame, to knock down.
    falls: fall::Falls,
    /// Who is in the air, to raise dust as they land.
    dust: dust::Dust,
    /// Where the door's panel last sent the door, where the match is
    /// decided.
    door: door::DoorDrive,
    /// The door commands a server's clients send.
    door_inbox: door::DoorInbox,
}

impl Courtyard {
    /// A run that plays `session`, steered by `pilot`.
    pub fn new(session: Session, pilot: Pilot) -> Self {
        Self {
            session,
            pilot,
            ..Self::default()
        }
    }

    /// What this run's player has predicted, on a client.
    pub fn prediction(&self) -> &Prediction<Steer> {
        &self.prediction
    }
}

/// The player this run plays: alone, or a host, the server's peer's; a
/// client's own once the server has sent it.
pub fn player(tick: &Tick<'_>) -> Option<Entity> {
    let local = match tick.net.local_id() {
        Some(peer) => peer,
        None if !tick.net.is_active() => PeerId::SERVER,
        None => return None,
    };
    follow::own_player(tick.world, local)
}

/// Whether this end decides the match: a server, or a run with no session.
fn decides(tick: &Tick<'_>) -> bool {
    !tick.net.is_active() || tick.net.is_server()
}

/// Whether this end is a dedicated server: a server with no player of
/// its own, which draws nobody.
fn dedicated(tick: &Tick<'_>) -> bool {
    tick.net.is_server() && player(tick).is_none()
}

/// Shows every player moving as its replicated velocity says — standing,
/// off the floor.
fn show_players(world: &mut World, delta: f32) {
    let players: Vec<(Entity, Vec2)> = world
        .query::<Player>()
        .map(|(entity, player)| (entity, player.shown_velocity()))
        .collect();
    for (player, velocity) in players {
        animate::show(world, player, velocity, delta);
    }
}

impl Game for Courtyard {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry
            .register::<Player>(Player::NAME)
            .with_template()
            .replicated();
        registry.register::<Gem>(Gem::NAME).with_template();
        registry.register::<TvBall>(TvBall::NAME).with_template();
        registry
            .register::<TvPaddle>(TvPaddle::NAME)
            .with_template();
    }

    fn start(&mut self, tick: &mut Tick<'_>) {
        menu::Menu::start(tick.world);
        // The quality, the volumes and the window this player chose before.
        if self.pilot == Pilot::Keys {
            Settings::apply_saved(tick);
        }
        self.session.begin(tick);
        // Alone, this run is the only player; in a lobby, every player —
        // the host's too — is spawned when the match starts.
        if !tick.net.is_active() && self.session == Session::Solo {
            authority::spawn_once(tick, PeerId::SERVER);
        }
        // A player picks from the lobby screen; a bot finds its own way.
        if self.session != Session::Solo && self.pilot == Pilot::Keys {
            self.screen.open(tick);
        }
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        // The frame the lobby closes too: the Escape that backed out of it
        // is not the one that opens the options.
        let lobby = self.screen.is_open();
        match self.pilot {
            Pilot::Keys => self.screen.update(tick),
            Pilot::Bot => self.bot.update(tick),
            Pilot::Still => {}
        }
        if decides(tick) {
            authority::follow_peers(tick);
        } else {
            remote::hold_remote_bodies(tick.world);
        }
        // A dedicated server shows no menu; a host in its lobby has no player
        // yet, and does.
        let unseen = dedicated(tick) && !lobby;
        if !unseen && !self.menu.update(tick, lobby) {
            look::grab_cursor(tick);
            look::turn_by_mouse(tick);
        }
        // A client draws the gems as the server turns them.
        if decides(tick) {
            gems::spin(tick.world, tick.delta);
        }
        // On this screen alone: what one player's TV shows is theirs.
        self.tv_off ^= tv::switched(tick.world, tick.pointer_events_3d);
        self.door_panel(tick);
        if !self.tv_off {
            tv::play(tick.world, tick.delta);
        }
        show_players(tick.world, tick.delta);
        let mine = player(tick);
        if let Some(mine) = mine {
            follow::follow(tick.world, mine);
        }
        hud::draw(tick.world, mine);
        controls::show(tick.world, tick.input);
        if !dedicated(tick) {
            self.ground_marks(tick, mine);
        }
    }

    /// Every player's feet on the ground under them and its head turned
    /// to whoever is near, once the clips have posed them — on every end
    /// that draws them — and a stunned one's ragdoll switched, on every
    /// end but a server. A dedicated server draws nobody, and its tags
    /// meet capsules, which these do not move.
    fn late_update(&mut self, tick: &mut Tick<'_>) {
        if dedicated(tick) {
            return;
        }
        self.feet.place(tick.world, tick.physics_3d, tick.delta);
        gaze::look(tick.world, tick.delta);
        // A stunned player falls on every screen; the server, which
        // decides the match, never drops one.
        if !tick.net.is_server() {
            self.falls.turn(tick.world);
        }
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        if decides(tick) {
            self.door.drive(tick.world);
            authority::step(tick, self.steering(), &mut self.held);
        } else {
            self.predict(tick);
        }
    }
}

impl Courtyard {
    /// What this screen shows on the ground: the steps' prints and dust, and
    /// where this run's player would tag.
    fn ground_marks(&mut self, tick: &mut Tick<'_>, mine: Option<Entity>) {
        let steps = steps::taken(tick.world, tick.physics_3d, tick.clip_events);
        footprints::leave(tick, &steps);
        self.dust.raise(tick.world, &steps);
        let aimed = mine.and_then(|mine| {
            let direction = self.steering().aim(tick.world, mine)?;
            aim::lands(tick.world, tick.physics_3d, mine, direction)
        });
        aim::show(tick.world, mine, aimed);
    }

    /// Who steers this run's player now: nobody while its options are over
    /// the game.
    fn steering(&self) -> Pilot {
        match self.pilot {
            Pilot::Keys if self.menu.is_open() => Pilot::Still,
            pilot => pilot,
        }
    }

    /// The door's panel: a click on it aims the door where the match is
    /// decided, and is sent there from a client; a server takes its
    /// clients' too.
    fn door_panel(&mut self, tick: &mut Tick<'_>) {
        let clicked = door::clicked(tick.world, tick.ui);
        if !decides(tick) {
            if let Some(command) = clicked {
                door::send(tick.net, command);
            }
            return;
        }
        let mut asked: Vec<(PeerId, door::DoorCommand)> = clicked
            .map(|command| (PeerId::SERVER, command))
            .into_iter()
            .collect();
        if tick.net.is_server() {
            asked.extend(self.door_inbox.received(tick.net));
        }
        for (peer, command) in asked {
            log::debug!(
                "courtyard: {} asks the door {command:?}",
                tick.net.who(peer)
            );
            self.door.aim(tick.world, command);
        }
    }

    /// A client's step: its own player, ahead of the server, with what a
    /// tag it fires meets on this screen said in the log — in the step's
    /// first pass, after any correction, so it fires when the server's
    /// state would let it.
    fn predict(&mut self, tick: &mut Tick<'_>) {
        let Some(me) = tick.net.local_id() else {
            return;
        };
        let Some(mine) = self
            .prediction
            .entity()
            .or_else(|| Net::owned_by(tick.world, me))
        else {
            return;
        };
        let steer = self
            .steering()
            .steer(tick.input, tick.world, mine, &mut self.held);
        let (physics, gravity) = (tick.physics_3d, tick.gravity_3d);
        let before = self.prediction.entity();
        // Said after the step, when the tick's session can name the peers.
        let mut seen = Vec::new();
        tick.predict_with_pass(
            &mut self.prediction,
            steer,
            |world, entity, steer, step, pass: Pass| {
                let ready = world.get::<Player>(entity).is_some_and(Player::can_tag);
                if let (Pass::First, Some(fired), true) = (pass, steer.tag, ready) {
                    seen.push((fired, tag::seen_on_screen(world, physics, entity, fired)));
                }
                walk(world, physics, entity, steer, gravity, step, pass);
            },
        );
        for (fired, met) in seen {
            tag::say_seen_on_screen(tick.net, me, fired, met);
        }
        if before.is_none() && self.prediction.entity().is_some() {
            log::info!("courtyard: playing as {}, predicted", tick.net.who(me));
        }
    }
}

fanalor_core::export_game!(Courtyard::default());
