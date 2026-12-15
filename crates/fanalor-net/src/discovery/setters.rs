//! The `with_…` setters of [`Advertise`] and [`SearchOptions`]: how a
//! game builds one in a single expression, now that both are
//! `#[non_exhaustive]` (stage 173b).

use std::net::SocketAddr;
use std::time::Duration;

use super::{Advertise, DiscoveryLimits, DiscoveryScope, SearchOptions};

impl Advertise {
    /// A server advertised as `name`, of the game `game`, on the default
    /// port, limits and scope.
    pub fn new(name: impl Into<String>, game: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            game: game.into(),
            ..Self::default()
        }
    }

    /// This, with [`port`](Self::port) set.
    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    /// This, with [`name`](Self::name) set.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// This, with [`game`](Self::game) set.
    pub fn with_game(mut self, game: impl Into<String>) -> Self {
        self.game = game.into();
        self
    }

    /// This, with [`limits`](Self::limits) set.
    pub fn with_limits(mut self, limits: DiscoveryLimits) -> Self {
        self.limits = limits;
        self
    }

    /// This, with [`scope`](Self::scope) set.
    pub fn with_scope(mut self, scope: DiscoveryScope) -> Self {
        self.scope = scope;
        self
    }
}

impl SearchOptions {
    /// This, with [`port`](Self::port) set.
    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    /// This, with [`timeout`](Self::timeout) set.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// This, with [`resend`](Self::resend) set.
    pub fn with_resend(mut self, resend: Duration) -> Self {
        self.resend = resend;
        self
    }

    /// This, with [`broadcast`](Self::broadcast) set.
    pub fn with_broadcast(mut self, broadcast: bool) -> Self {
        self.broadcast = broadcast;
        self
    }

    /// This, with [`targets`](Self::targets) set.
    pub fn with_targets(mut self, targets: Vec<SocketAddr>) -> Self {
        self.targets = targets;
        self
    }

    /// This, with [`game`](Self::game) set.
    pub fn with_game(mut self, game: impl Into<String>) -> Self {
        self.game = game.into();
        self
    }

    /// This, with [`fingerprint`](Self::fingerprint) set.
    pub fn with_fingerprint(mut self, fingerprint: u64) -> Self {
        self.fingerprint = fingerprint;
        self
    }
}
