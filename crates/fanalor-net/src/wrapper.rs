//! A game's own layer between a session and its transport.

use std::fmt;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::Arc;

use crate::Transport;

type Wrap = dyn Fn(Box<dyn Transport>) -> Box<dyn Transport> + Send + Sync;

/// A function from a transport to one around it, kept in
/// [`NetConfig::wrapper`](crate::NetConfig::wrapper) and run once for each
/// session that configuration makes: the engine opens the sockets, the
/// game's transport stands between them and the connection.
///
/// The same function serves both ends — a client's one socket, a server's
/// UDP and WebSocket ones together (one
/// [`MultiTransport`](crate::MultiTransport)) — and what it answers must
/// forward everything it does not change, [`Transport::local_addrs`],
/// [`Transport::take_closed`] and [`Transport::close`] included, and say in
/// [`Transport::max_payload`] what is left of a datagram after what it adds.
///
/// Cloned, it is the same function, and equal; two made apart are not, even
/// from the same closure.
#[derive(Clone)]
pub struct TransportWrapper(Arc<Wrap>);

impl TransportWrapper {
    /// One that runs `wrap`.
    pub fn new(
        wrap: impl Fn(Box<dyn Transport>) -> Box<dyn Transport> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(wrap))
    }

    /// `transport`, wrapped.
    pub fn wrap(&self, transport: Box<dyn Transport>) -> Box<dyn Transport> {
        (self.0)(transport)
    }
}

impl fmt::Debug for TransportWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransportWrapper").finish_non_exhaustive()
    }
}

impl PartialEq for TransportWrapper {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

// The options that hold one are both, and a patch may not take that from
// them: a panic inside the function leaves nothing of ours half changed.
impl UnwindSafe for TransportWrapper {}
impl RefUnwindSafe for TransportWrapper {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HostOptions, NetConfig};

    #[test]
    fn it_is_equal_to_its_clones_only() {
        let config = NetConfig::default().with_wrapper(|inner| inner);
        assert_eq!(config, config.clone());
        assert_ne!(config, NetConfig::default());
        assert_ne!(config, NetConfig::default().with_wrapper(|inner| inner));
        assert_eq!(
            format!("{:?}", config.wrapper.expect("set")),
            "TransportWrapper { .. }"
        );
    }

    #[test]
    fn the_options_that_hold_one_are_as_portable_as_before() {
        fn portable<T: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe>() {}
        portable::<NetConfig>();
        portable::<HostOptions>();
    }

    #[test]
    fn it_is_no_part_of_the_fingerprint() {
        assert_eq!(
            NetConfig::default()
                .with_wrapper(|inner| inner)
                .fingerprint(),
            NetConfig::default().fingerprint(),
            "an older peer, or a listing, sees the same session"
        );
    }
}
