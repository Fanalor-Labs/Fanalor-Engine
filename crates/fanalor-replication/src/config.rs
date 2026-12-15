//! How replication is tuned, and the channels it travels on.

use fanalor_net::{ChannelId, ChannelKind, NetConfig, DEFAULT_CHANNELS};

use crate::{Interest, LagCompensation};

/// The three channels replication owns, beside the game's.
///
/// Its own, so the game's messages never queue behind a snapshot and a
/// snapshot never reaches the game's [`received`] — and so the sequenced
/// snapshot channel orders snapshots only, not snapshots among chat.
///
/// [`received`]: fanalor_net::Endpoint::messages
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` and changed field by field or through its `with_…`
/// setters; a struct literal does not compile
/// (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_replication::ReplicationChannels as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         state: s.state,
///         control: s.control,
///         input: s.input,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReplicationChannels {
    /// Snapshots, server to client: unreliable-sequenced — a late snapshot
    /// is worth nothing once a newer one is in.
    pub state: ChannelId,
    /// What must arrive: the component names a server replicates, sent once
    /// per client. Reliable-ordered.
    pub control: ChannelId,
    /// Client to server: which snapshots arrived, and the player's inputs.
    /// Unreliable-sequenced; every message carries the recent inputs again,
    /// so one lost costs nothing.
    pub input: ChannelId,
}

impl ReplicationChannels {
    /// The three right after [`DEFAULT_CHANNELS`]: `3`, `4` and `5`.
    pub const DEFAULT: Self = Self {
        state: ChannelId(DEFAULT_CHANNELS.len() as u8),
        control: ChannelId(DEFAULT_CHANNELS.len() as u8 + 1),
        input: ChannelId(DEFAULT_CHANNELS.len() as u8 + 2),
    };

    fn kinds(&self) -> [(ChannelId, ChannelKind); 3] {
        [
            (self.state, ChannelKind::UnreliableSequenced),
            (self.control, ChannelKind::ReliableOrdered),
            (self.input, ChannelKind::UnreliableSequenced),
        ]
    }

    /// Whether `config` carries these channels with the kinds replication
    /// needs. A session made without [`ReplicationConfig::net_config`]
    /// does not, and replication stays off for it rather than misreading
    /// a game channel.
    pub fn fit(&self, config: &NetConfig) -> bool {
        self.kinds()
            .iter()
            .all(|(id, kind)| config.channels.get(usize::from(id.0)) == Some(kind))
    }
}

impl Default for ReplicationChannels {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// How the server replicates, and how a client shows what it is sent.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_replication::ReplicationConfig as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         channels: s.channels,
///         bytes_per_snapshot: s.bytes_per_snapshot,
///         snapshot_interval: s.snapshot_interval,
///         history: s.history,
///         max_buffered_inputs: s.max_buffered_inputs,
///         max_input_size: s.max_input_size,
///         input_redundancy: s.input_redundancy,
///         min_delay_snapshots: s.min_delay_snapshots,
///         interest: s.interest,
///         lag_compensation: s.lag_compensation,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ReplicationConfig {
    /// The channels it travels on: [`ReplicationChannels::DEFAULT`].
    pub channels: ReplicationChannels,
    /// The most bytes of snapshot one client is sent per snapshot. The
    /// default, 1000, keeps a snapshot inside one datagram with room for
    /// its packet's header — 60 KB/s at 60 snapshots a second. What does
    /// not fit waits, its priority banked, for the next.
    pub bytes_per_snapshot: usize,
    /// A snapshot every this many server ticks: `1`, every tick.
    pub snapshot_interval: u32,
    /// Sent snapshots a server remembers per client, waiting for their
    /// acks. One older than this is taken as lost.
    pub history: usize,
    /// The most inputs a server holds per client before it drops the
    /// oldest: a client running fast, or a burst after a stall, must not
    /// queue its inputs into seconds of latency.
    pub max_buffered_inputs: usize,
    /// The largest one encoded input may be, in bytes; a bigger one is a
    /// client misbehaving, and is dropped.
    pub max_input_size: usize,
    /// How many recent inputs a client sends with every message, so a lost
    /// one is carried by the next.
    pub input_redundancy: usize,
    /// The least interpolation delay, in snapshot intervals, whatever the
    /// measured jitter: two snapshots must be in hand to draw between.
    pub min_delay_snapshots: f32,
    /// Interest management: each client is sent only the entities near what
    /// it watches. `None`, the default, sends every client every replicated
    /// entity. Only the server's is read.
    pub interest: Option<Interest>,
    /// Lag compensation: how much of the past the server keeps of its
    /// `LagCompensated` colliders, and how far back a client's shot may be
    /// tested. On by default — it records only what a game marks; `None`
    /// keeps nothing, and every rewound query is a query of the world as
    /// it is. Only the server's is read.
    pub lag_compensation: Option<LagCompensation>,
}

impl Default for ReplicationConfig {
    fn default() -> Self {
        Self {
            channels: ReplicationChannels::DEFAULT,
            bytes_per_snapshot: 1000,
            snapshot_interval: 1,
            history: 64,
            max_buffered_inputs: 8,
            max_input_size: 256,
            input_redundancy: 8,
            min_delay_snapshots: 1.0,
            interest: None,
            lag_compensation: Some(LagCompensation::default()),
        }
    }
}

impl ReplicationConfig {
    /// This, with [`channels`](Self::channels) set.
    pub fn with_channels(mut self, channels: ReplicationChannels) -> Self {
        self.channels = channels;
        self
    }

    /// This, with [`bytes_per_snapshot`](Self::bytes_per_snapshot) set.
    pub fn with_bytes_per_snapshot(mut self, bytes_per_snapshot: usize) -> Self {
        self.bytes_per_snapshot = bytes_per_snapshot;
        self
    }

    /// This, with [`snapshot_interval`](Self::snapshot_interval) set.
    pub fn with_snapshot_interval(mut self, snapshot_interval: u32) -> Self {
        self.snapshot_interval = snapshot_interval;
        self
    }

    /// This, with [`history`](Self::history) set.
    pub fn with_history(mut self, history: usize) -> Self {
        self.history = history;
        self
    }

    /// This, with [`max_buffered_inputs`](Self::max_buffered_inputs) set.
    pub fn with_max_buffered_inputs(mut self, max_buffered_inputs: usize) -> Self {
        self.max_buffered_inputs = max_buffered_inputs;
        self
    }

    /// This, with [`max_input_size`](Self::max_input_size) set.
    pub fn with_max_input_size(mut self, max_input_size: usize) -> Self {
        self.max_input_size = max_input_size;
        self
    }

    /// This, with [`input_redundancy`](Self::input_redundancy) set.
    pub fn with_input_redundancy(mut self, input_redundancy: usize) -> Self {
        self.input_redundancy = input_redundancy;
        self
    }

    /// This, with [`min_delay_snapshots`](Self::min_delay_snapshots) set.
    pub fn with_min_delay_snapshots(mut self, min_delay_snapshots: f32) -> Self {
        self.min_delay_snapshots = min_delay_snapshots;
        self
    }

    /// This, with [`interest`](Self::interest) set.
    pub fn with_interest(mut self, interest: Option<Interest>) -> Self {
        self.interest = interest;
        self
    }

    /// This, with [`lag_compensation`](Self::lag_compensation) set.
    pub fn with_lag_compensation(mut self, lag_compensation: Option<LagCompensation>) -> Self {
        self.lag_compensation = lag_compensation;
        self
    }
}

impl ReplicationConfig {
    /// `base` with replication's channels in place — extended with the
    /// game's own channel kinds kept, the three put where
    /// [`channels`](Self::channels) says — and its wire version
    /// ([`REPLICATION_WIRE_VERSION`](crate::REPLICATION_WIRE_VERSION)) as
    /// the session's `layer_version`. Both ends must make their
    /// session's config this way — the handshake's fingerprint covers the
    /// channel layout and the layer version, so a client without them, or
    /// with another build's replication wire, is refused at the door.
    ///
    /// A game channel already at one of those ids is overwritten, with a
    /// warning: pick other ids for replication if a game needs more than
    /// the default three.
    pub fn net_config(&self, mut base: NetConfig) -> NetConfig {
        base.layer_version = crate::REPLICATION_WIRE_VERSION;
        for (id, kind) in self.channels.kinds() {
            let index = usize::from(id.0);
            if base.channels.len() <= index {
                base.channels
                    .resize(index + 1, ChannelKind::ReliableOrdered);
            } else if index >= DEFAULT_CHANNELS.len() && base.channels[index] != kind {
                log::warn!(
                    "channel {} is the game's {:?}; replication takes it as {:?}",
                    id.0,
                    base.channels[index],
                    kind
                );
            }
            base.channels[index] = kind;
        }
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_config_gets_three_more_channels() {
        let config = ReplicationConfig::default();
        let net = config.net_config(NetConfig::default());
        assert_eq!(net.channels.len(), 6);
        assert_eq!(&net.channels[..3], &DEFAULT_CHANNELS);
        assert!(config.channels.fit(&net));
        assert_eq!(net.layer_version, crate::REPLICATION_WIRE_VERSION);
        assert!(!config.channels.fit(&NetConfig::default()));
        // Idempotent.
        assert_eq!(config.net_config(net.clone()), net);
    }
}
