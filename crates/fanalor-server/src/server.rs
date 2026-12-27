//! The server: a headless game hosting a session, stepped one fixed tick at
//! a time.

use std::time::{Duration, Instant};

use fanalor_assets::AssetPath;
use fanalor_core::net::{Address, HostOptions, NetEvent, PeerId, SessionError, Transport};
use fanalor_core::{App, Headless, Net};

use crate::{Pacer, ServerError, ServerOptions};

/// A headless game hosting a session, stepped one fixed tick at a time.
pub struct Server {
    session: Headless,
    step: Duration,
    ticks: u64,
}

impl Server {
    /// Hosts `app` — built as a game builds it, its ticks and registry
    /// included — with its world as it is, on the ports
    /// [`ServerOptions::host`] names. A game with a transport of its own
    /// around those sockets sets
    /// [`NetConfig::wrapper`](fanalor_core::net::NetConfig::wrapper) in
    /// `options.host.config`.
    pub fn new(app: App, options: &ServerOptions) -> Result<Self, ServerError> {
        Self::host(Headless::new(app), options, |net, host| net.host(host))
    }

    /// Loads `scene` into `app` (from its asset root) and hosts it.
    pub fn open(app: App, scene: &AssetPath, options: &ServerOptions) -> Result<Self, ServerError> {
        let session = Headless::open(app, scene).map_err(ServerError::Scene)?;
        Self::host(session, options, |net, host| net.host(host))
    }

    /// [`new`](Self::new) on a transport already made — a relay's, an
    /// in-memory one — in place of the ports `options` name, which are not
    /// read. Everything else in `options` holds.
    pub fn new_on(
        app: App,
        transport: impl Transport + 'static,
        options: &ServerOptions,
    ) -> Result<Self, ServerError> {
        Self::host(Headless::new(app), options, |net, host| {
            net.host_transport(transport, host)
        })
    }

    /// [`open`](Self::open) on a transport already made, as
    /// [`new_on`](Self::new_on) is [`new`](Self::new).
    pub fn open_on(
        app: App,
        scene: &AssetPath,
        transport: impl Transport + 'static,
        options: &ServerOptions,
    ) -> Result<Self, ServerError> {
        let session = Headless::open(app, scene).map_err(ServerError::Scene)?;
        Self::host(session, options, |net, host| {
            net.host_transport(transport, host)
        })
    }

    fn host(
        mut session: Headless,
        options: &ServerOptions,
        start: impl FnOnce(&mut Net, &HostOptions) -> Result<(), SessionError>,
    ) -> Result<Self, ServerError> {
        let host = options.host.clone().with_listen(false);
        if let Some(lobby) = &options.lobby {
            session.net_mut().enable_lobby(lobby.clone());
        }
        start(session.net_mut(), &host).map_err(ServerError::Session)?;
        Ok(Self {
            session,
            step: Duration::from_secs_f64(1.0 / f64::from(options.tick_rate.max(1))),
            ticks: 0,
        })
    }

    /// One tick: a frame of the scene a step long — the network received,
    /// the game's ticks, the physics, the network flushed. The joins and
    /// leaves it saw are logged and in [`events`](Self::events).
    pub fn tick(&mut self) {
        self.session.step(1, self.step.as_secs_f32());
        self.ticks += 1;
        for event in self.session.net().events() {
            match event {
                NetEvent::Connected(peer) => log::info!("{peer} joined"),
                NetEvent::Disconnected { peer, reason } => log::info!("{peer} left: {reason}"),
            }
        }
    }

    /// Ticks on the wall clock, sleeping between, until `keep_going` says
    /// stop — asked after every tick — or the game asks to quit
    /// (`tick.quit()`), after the tick it asked in. Either way the server
    /// is still hosting: [`shut_down`](Self::shut_down) tells the clients.
    pub fn run(&mut self, mut keep_going: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        let mut pacer = Pacer::new(self.step);
        loop {
            for _ in 0..pacer.due(start.elapsed()) {
                self.tick();
                if self.session.quit_requested() {
                    log::info!("the game asked to quit; stopping");
                    return;
                }
                if !keep_going(self) {
                    return;
                }
            }
            std::thread::sleep(pacer.wait(start.elapsed()));
        }
    }

    /// Ticks on the wall clock for `duration`, or until the game asks to
    /// quit, as [`run`](Self::run) does.
    pub fn run_for(&mut self, duration: Duration) {
        let start = Instant::now();
        self.run(|_| start.elapsed() < duration);
    }

    /// What the last tick's receive brought: joins, leaves, kicks,
    /// timeouts.
    pub fn events(&self) -> &[NetEvent] {
        self.session.net().events()
    }

    /// The clients connected now.
    pub fn clients(&self) -> Vec<PeerId> {
        self.session.net().peers().collect()
    }

    /// Removes a client, telling it it was kicked; the server sees the
    /// leave in the next tick's events.
    pub fn kick(&mut self, peer: PeerId) {
        self.session.net_mut().kick(peer);
    }

    /// Where clients reach the server: one address per transport.
    pub fn addresses(&self) -> Vec<Address> {
        self.session
            .net()
            .endpoint()
            .map(|e| e.local_addrs())
            .unwrap_or_default()
    }

    /// Where the server answers LAN probes, if it does.
    pub fn discovery_addr(&self) -> Option<std::net::SocketAddr> {
        self.session.net().discovery_addr()
    }

    /// Ticks run so far.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// How long a tick is.
    pub fn step(&self) -> Duration {
        self.step
    }

    /// The headless game underneath: its world, its network session.
    pub fn headless(&self) -> &Headless {
        &self.session
    }

    /// The headless game underneath, mutably.
    pub fn headless_mut(&mut self) -> &mut Headless {
        &mut self.session
    }

    /// Tells every client the server is shutting down and stops hosting;
    /// dropping the server does the same.
    pub fn shut_down(&mut self) {
        self.session.net_mut().stop();
        // One more tick hands out the goodbyes and lets the session go.
        self.tick();
    }
}
