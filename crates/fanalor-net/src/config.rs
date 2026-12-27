//! What both ends of a connection have to agree on, and the limits each
//! holds the other to.

use std::time::Duration;

use crate::channel::{fragments_for, reserve, ChannelKind, DEFAULT_CHANNELS, MAX_CHANNELS};
use crate::{Transport, TransportWrapper, WrapContext};

/// The version of this crate's wire protocol. A peer speaking another is
/// refused at the handshake with
/// [`DisconnectReason::ProtocolMismatch`](crate::DisconnectReason::ProtocolMismatch).
pub const PROTOCOL_VERSION: u16 = 1;

/// The largest message any configuration may allow: past it a message is
/// better streamed in parts the game chooses.
pub const MAX_MESSAGE_LIMIT: usize = 16 * 1024 * 1024;

/// How a session behaves. Client and server must agree on
/// [`protocol`](Self::protocol), [`layer_version`](Self::layer_version),
/// [`lobby_version`](Self::lobby_version), [`channels`](Self::channels),
/// [`max_message_size`](Self::max_message_size) and
/// [`channel_budget`](Self::channel_budget): together they make the
/// fingerprint checked at the handshake, so a mismatch is refused there
/// rather than discovered as a broken message later.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_net::NetConfig as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         protocol: s.protocol,
///         layer_version: s.layer_version,
///         lobby_version: s.lobby_version,
///         channels: s.channels,
///         max_clients: s.max_clients,
///         max_message_size: s.max_message_size,
///         channel_budget: s.channel_budget,
///         keepalive: s.keepalive,
///         timeout: s.timeout,
///         connect_timeout: s.connect_timeout,
///         max_packets_per_flush: s.max_packets_per_flush,
///         wrapper: s.wrapper,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct NetConfig {
    /// The game's own protocol: a number it changes whenever its messages
    /// do, so an old client is refused instead of misreading a new server.
    pub protocol: u64,
    /// The wire version of the engine layer carried on this session's
    /// channels — replication sets its own (`REPLICATION_WIRE_VERSION`)
    /// when it is on — so a peer whose layer reads other bytes is refused
    /// at the handshake rather than failing every decode after it. `0`,
    /// the default, is no layer, and leaves the fingerprint as it was.
    pub layer_version: u32,
    /// The wire version of the lobby carried on this session —
    /// [`LOBBY_WIRE_VERSION`](crate::LOBBY_WIRE_VERSION) when
    /// [`LobbyConfig::net_config`](crate::LobbyConfig::net_config) made it —
    /// so a peer whose lobby reads other bytes, or that has none, is
    /// refused at the handshake. `0`, the default, is no lobby, and leaves
    /// the fingerprint as it was.
    pub lobby_version: u32,
    /// The channels, in [`ChannelId`](crate::ChannelId) order. At most
    /// [`MAX_CHANNELS`]; more are dropped.
    pub channels: Vec<ChannelKind>,
    /// Clients a server holds at once; one more is refused with
    /// [`DisconnectReason::ServerFull`](crate::DisconnectReason::ServerFull).
    pub max_clients: usize,
    /// The longest message, in bytes. At most [`MAX_MESSAGE_LIMIT`].
    pub max_message_size: usize,
    /// The bytes a channel may hold for one peer: sent and not yet
    /// acknowledged on one end, received and not yet whole (or not yet in
    /// order) on the other. A peer that makes us hold more is cut off as
    /// hostile. Raised to fit at least one largest message.
    pub channel_budget: usize,
    /// Silence after which a packet is sent anyway, to keep the connection
    /// (and its acks) alive.
    pub keepalive: Duration,
    /// Silence from a connected peer after which it is dropped.
    pub timeout: Duration,
    /// How long a client tries to connect before it gives up.
    pub connect_timeout: Duration,
    /// Datagrams one flush may send to one peer — the bandwidth a tick may
    /// spend on it. What does not fit waits for the next.
    pub max_packets_per_flush: usize,
    /// What every session made with this puts between itself and its
    /// transport: a game's own encryption, a compressor, a counter. `None`,
    /// the default, is nothing. Both ends must wrap alike: a client that
    /// does not is not refused but never understood, and gives up at
    /// [`connect_timeout`](Self::connect_timeout). It is no part of the
    /// fingerprint, and LAN discovery, a socket of its own, is not wrapped.
    pub wrapper: Option<TransportWrapper>,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            protocol: 0,
            layer_version: 0,
            lobby_version: 0,
            channels: DEFAULT_CHANNELS.to_vec(),
            max_clients: 64,
            max_message_size: 64 * 1024,
            channel_budget: 1024 * 1024,
            keepalive: Duration::from_millis(250),
            timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(5),
            max_packets_per_flush: 64,
            wrapper: None,
        }
    }
}

impl NetConfig {
    /// This, with [`protocol`](Self::protocol) set.
    pub fn with_protocol(mut self, protocol: u64) -> Self {
        self.protocol = protocol;
        self
    }

    /// This, with [`layer_version`](Self::layer_version) set.
    pub fn with_layer_version(mut self, layer_version: u32) -> Self {
        self.layer_version = layer_version;
        self
    }

    /// This, with [`lobby_version`](Self::lobby_version) set.
    pub fn with_lobby_version(mut self, lobby_version: u32) -> Self {
        self.lobby_version = lobby_version;
        self
    }

    /// This, with [`channels`](Self::channels) set.
    pub fn with_channels(mut self, channels: Vec<ChannelKind>) -> Self {
        self.channels = channels;
        self
    }

    /// This, with [`max_clients`](Self::max_clients) set.
    pub fn with_max_clients(mut self, max_clients: usize) -> Self {
        self.max_clients = max_clients;
        self
    }

    /// This, with [`max_message_size`](Self::max_message_size) set.
    pub fn with_max_message_size(mut self, max_message_size: usize) -> Self {
        self.max_message_size = max_message_size;
        self
    }

    /// This, with [`channel_budget`](Self::channel_budget) set.
    pub fn with_channel_budget(mut self, channel_budget: usize) -> Self {
        self.channel_budget = channel_budget;
        self
    }

    /// This, with [`keepalive`](Self::keepalive) set.
    pub fn with_keepalive(mut self, keepalive: Duration) -> Self {
        self.keepalive = keepalive;
        self
    }

    /// This, with [`timeout`](Self::timeout) set.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// This, with [`connect_timeout`](Self::connect_timeout) set.
    pub fn with_connect_timeout(mut self, connect_timeout: Duration) -> Self {
        self.connect_timeout = connect_timeout;
        self
    }

    /// This, with [`max_packets_per_flush`](Self::max_packets_per_flush) set.
    pub fn with_max_packets_per_flush(mut self, max_packets_per_flush: usize) -> Self {
        self.max_packets_per_flush = max_packets_per_flush;
        self
    }

    /// This, with [`wrapper`](Self::wrapper) set to one running `wrap` on
    /// the transport of each session it makes, whichever way that is made —
    /// `host`, `join`, a dedicated server, a lobby screen — and told which
    /// end that is.
    pub fn with_wrapper(
        mut self,
        wrap: impl Fn(Box<dyn Transport>, &WrapContext) -> Box<dyn Transport> + Send + Sync + 'static,
    ) -> Self {
        self.wrapper = Some(TransportWrapper::new(wrap));
        self
    }
}

impl NetConfig {
    /// The configuration with every limit brought into range, so nothing
    /// downstream has to ask.
    pub(crate) fn validated(mut self) -> Self {
        self.channels.truncate(MAX_CHANNELS);
        self.max_message_size = self.max_message_size.min(MAX_MESSAGE_LIMIT);
        let largest = reserve(fragments_for(self.max_message_size) as u16);
        self.channel_budget = self.channel_budget.max(largest);
        self.max_packets_per_flush = self.max_packets_per_flush.max(1);
        self.keepalive = self.keepalive.max(Duration::from_millis(1));
        self
    }

    /// The most fragments one message may be split into.
    pub(crate) fn max_fragments(&self) -> u16 {
        fragments_for(self.max_message_size) as u16
    }

    /// What both ends must agree on, hashed (FNV-1a, 64-bit): the number
    /// the handshake compares, and LAN discovery advertises so a client
    /// can tell a server it could join from one it could not. Hash the
    /// config a session is actually made with (after
    /// `ReplicationConfig::net_config` and
    /// [`LobbyConfig::net_config`](crate::LobbyConfig::net_config)); the
    /// limits are brought into range first, as an endpoint does.
    pub fn fingerprint(&self) -> u64 {
        self.clone().validated().raw_fingerprint()
    }

    /// [`fingerprint`](Self::fingerprint) of a config already validated.
    pub(crate) fn raw_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for &byte in bytes {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        eat(&self.protocol.to_le_bytes());
        if self.layer_version != 0 {
            eat(&self.layer_version.to_le_bytes());
        }
        // Tagged, so a lobby version is never read as a layer version.
        if self.lobby_version != 0 {
            eat(b"lobby");
            eat(&self.lobby_version.to_le_bytes());
        }
        eat(&(self.max_message_size as u64).to_le_bytes());
        eat(&(self.channel_budget as u64).to_le_bytes());
        for kind in &self.channels {
            eat(&[kind.code()]);
        }
        hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_must_match_changes_the_fingerprint_and_what_need_not_does_not() {
        let base = NetConfig::default().validated();
        let other_game = NetConfig {
            protocol: 1,
            ..NetConfig::default()
        }
        .validated();
        let other_channels = NetConfig {
            channels: vec![ChannelKind::ReliableOrdered],
            ..NetConfig::default()
        }
        .validated();
        let other_layer = NetConfig {
            layer_version: 2,
            ..NetConfig::default()
        }
        .validated();
        let other_lobby = NetConfig {
            lobby_version: 2,
            ..NetConfig::default()
        }
        .validated();
        let lobby_as_layer = NetConfig {
            layer_version: 2,
            lobby_version: 0,
            ..NetConfig::default()
        }
        .validated();
        let other_timeout = NetConfig {
            timeout: Duration::from_secs(1),
            ..NetConfig::default()
        }
        .validated();

        assert_ne!(base.fingerprint(), other_game.fingerprint());
        assert_ne!(base.fingerprint(), other_channels.fingerprint());
        assert_ne!(base.fingerprint(), other_layer.fingerprint());
        assert_ne!(base.fingerprint(), other_lobby.fingerprint());
        assert_ne!(other_lobby.fingerprint(), lobby_as_layer.fingerprint());
        assert_eq!(base.fingerprint(), other_timeout.fingerprint());
    }

    #[test]
    fn limits_are_brought_into_range() {
        let config = NetConfig {
            channels: vec![ChannelKind::ReliableOrdered; 100],
            max_message_size: usize::MAX,
            channel_budget: 0,
            max_packets_per_flush: 0,
            ..NetConfig::default()
        }
        .validated();

        assert_eq!(config.channels.len(), MAX_CHANNELS);
        assert_eq!(config.max_message_size, MAX_MESSAGE_LIMIT);
        assert!(config.channel_budget >= MAX_MESSAGE_LIMIT);
        assert_eq!(config.max_packets_per_flush, 1);
    }
}
