//! [`LobbyConfig`]'s `with_…` setters: how a game builds one in a single
//! expression, now that it is `#[non_exhaustive]` (stage 173b).

use std::time::Duration;

use super::{LateJoin, LobbyConfig};
use crate::ChannelId;

impl LobbyConfig {
    /// This, with [`channel`](Self::channel) set.
    pub fn with_channel(mut self, channel: ChannelId) -> Self {
        self.channel = channel;
        self
    }

    /// This, with [`max_players`](Self::max_players) set.
    pub fn with_max_players(mut self, max_players: usize) -> Self {
        self.max_players = max_players;
        self
    }

    /// This, with [`min_players`](Self::min_players) set.
    pub fn with_min_players(mut self, min_players: usize) -> Self {
        self.min_players = min_players;
        self
    }

    /// This, with [`max_name_chars`](Self::max_name_chars) set.
    pub fn with_max_name_chars(mut self, max_name_chars: usize) -> Self {
        self.max_name_chars = max_name_chars;
        self
    }

    /// This, with [`late_join`](Self::late_join) set.
    pub fn with_late_join(mut self, late_join: LateJoin) -> Self {
        self.late_join = late_join;
        self
    }

    /// This, with [`name`](Self::name) set.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// This, with [`refusal_grace`](Self::refusal_grace) set.
    pub fn with_refusal_grace(mut self, refusal_grace: Duration) -> Self {
        self.refusal_grace = refusal_grace;
        self
    }

    /// This, with [`join_timeout`](Self::join_timeout) set.
    pub fn with_join_timeout(mut self, join_timeout: Option<Duration>) -> Self {
        self.join_timeout = join_timeout;
        self
    }
}
