//! The `with_…` setters of the settings a game builds beside
//! [`ReplicationConfig`](crate::ReplicationConfig): its lag compensation,
//! its interest and its channels. All three are `#[non_exhaustive]` (stage
//! 173b), so outside this crate they are built through these.

use std::time::Duration;

use fanalor_net::ChannelId;

use crate::{Interest, LagCompensation, ReplicationChannels};

impl LagCompensation {
    /// This, with [`history`](Self::history) set.
    pub fn with_history(mut self, history: Duration) -> Self {
        self.history = history;
        self
    }

    /// This, with [`max_rewind`](Self::max_rewind) set.
    pub fn with_max_rewind(mut self, max_rewind: Duration) -> Self {
        self.max_rewind = max_rewind;
        self
    }

    /// This, with [`slack`](Self::slack) set.
    pub fn with_slack(mut self, slack: Duration) -> Self {
        self.slack = slack;
        self
    }
}

impl Interest {
    /// This, with [`radius`](Self::radius) set.
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// This, with [`cell_size`](Self::cell_size) set.
    pub fn with_cell_size(mut self, cell_size: f32) -> Self {
        self.cell_size = cell_size;
        self
    }

    /// This, with [`hysteresis`](Self::hysteresis) set.
    pub fn with_hysteresis(mut self, hysteresis: f32) -> Self {
        self.hysteresis = hysteresis;
        self
    }
}

impl ReplicationChannels {
    /// This, with [`state`](Self::state) set.
    pub fn with_state(mut self, state: ChannelId) -> Self {
        self.state = state;
        self
    }

    /// This, with [`control`](Self::control) set.
    pub fn with_control(mut self, control: ChannelId) -> Self {
        self.control = control;
        self
    }

    /// This, with [`input`](Self::input) set.
    pub fn with_input(mut self, input: ChannelId) -> Self {
        self.input = input;
        self
    }
}
