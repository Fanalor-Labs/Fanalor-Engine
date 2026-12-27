//! A game's own layer between a session and its transport.

use std::fmt;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::Arc;

use crate::{Address, Transport};

/// Which end of a session a transport is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionRole {
    /// The one others join: a dedicated server, or a listen server, whose
    /// host plays without sending anything.
    Server,
    /// One that joins.
    Client {
        /// The server it dials, as its transport names it: resolved, so not
        /// the name a player typed, and [`Address::Server`] in a browser.
        server: Address,
    },
}

/// What a [`TransportWrapper`]'s function is told of the session it wraps a
/// transport for.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made by its constructors, [`server`](Self::server) and
/// [`client`](Self::client); a struct literal does not compile (stage 173b,
/// docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_net::WrapContext as S;
///
/// fn rebuilt(s: S) -> S {
///     S { role: s.role }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct WrapContext {
    /// Which end it is. The two ends of an encrypted session are not alike:
    /// the server holds the private key and a client the public one, and
    /// what each sends is sealed under a key, or at least a nonce, the other
    /// never seals with.
    pub role: SessionRole,
}

impl WrapContext {
    /// A server's.
    pub fn server() -> Self {
        Self {
            role: SessionRole::Server,
        }
    }

    /// That of a client dialling `server`.
    pub fn client(server: Address) -> Self {
        Self {
            role: SessionRole::Client { server },
        }
    }
}

type Wrap = dyn Fn(Box<dyn Transport>, &WrapContext) -> Box<dyn Transport> + Send + Sync;

/// A function from a transport to one around it, kept in
/// [`NetConfig::wrapper`](crate::NetConfig::wrapper) and run once for each
/// session that configuration makes: the engine opens the sockets, the
/// game's transport stands between them and the connection.
///
/// The same function serves both ends, and [`WrapContext::role`] says which
/// it is wrapping: a client's one socket, or a server's UDP and WebSocket
/// ones together (one [`MultiTransport`](crate::MultiTransport)).
///
/// What it answers must
/// - forward everything it does not change, [`Transport::local_addrs`],
///   [`Transport::take_closed`] and [`Transport::close`] included;
/// - say in [`Transport::max_payload`] what is left of a datagram after what
///   it adds;
/// - bound what it drops: see [`Transport::recv`].
///
/// It wraps datagrams. What a stream transport says to open its stream — a
/// WebSocket's HTTP upgrade — is below it, and in the clear.
///
/// Cloned, it is the same function, and equal; two made apart are not, even
/// from the same closure.
#[derive(Clone)]
pub struct TransportWrapper(Arc<Wrap>);

impl TransportWrapper {
    /// One that runs `wrap`.
    pub fn new(
        wrap: impl Fn(Box<dyn Transport>, &WrapContext) -> Box<dyn Transport> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(wrap))
    }

    /// `transport`, wrapped for the end `context` names.
    pub fn wrap(&self, transport: Box<dyn Transport>, context: &WrapContext) -> Box<dyn Transport> {
        (self.0)(transport, context)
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
        let config = NetConfig::default().with_wrapper(|inner, _| inner);
        assert_eq!(config, config.clone());
        assert_ne!(config, NetConfig::default());
        assert_ne!(config, NetConfig::default().with_wrapper(|inner, _| inner));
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
                .with_wrapper(|inner, _| inner)
                .fingerprint(),
            NetConfig::default().fingerprint(),
            "an older peer, or a listing, sees the same session"
        );
    }
}
