//! Hosting and joining by address: the transports a game needs, made from
//! a port or a URL, so a game says "host on 7777" or "join
//! udp://10.0.0.2:7777" and nothing about sockets.

use std::fmt;
use std::net::SocketAddr;

use crate::{Address, Endpoint, NetConfig, Transport, MIN_DATAGRAM};

/// The UDP port a host listens on unless told otherwise.
pub const DEFAULT_UDP_PORT: u16 = 7777;

/// The WebSocket port a host listens on unless told otherwise — one above
/// the UDP one.
pub const DEFAULT_WEBSOCKET_PORT: u16 = 7778;

/// How a game hosts a session.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_net::HostOptions as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         bind: s.bind,
///         udp_port: s.udp_port,
///         websocket_port: s.websocket_port,
///         listen: s.listen,
///         config: s.config,
///         discovery: s.discovery,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct HostOptions {
    /// The interface to listen on: `0.0.0.0` for every one, `127.0.0.1` for
    /// this machine only.
    pub bind: std::net::IpAddr,
    /// The UDP port for native clients, `Some(0)` for any free one, `None`
    /// for no UDP.
    pub udp_port: Option<u16>,
    /// The WebSocket port for browser clients, `Some(0)` for any free one,
    /// `None` for none.
    pub websocket_port: Option<u16>,
    /// Whether the hosting process plays too — a listen server. Its own
    /// player is [`PeerId::SERVER`](crate::PeerId::SERVER), and joins the
    /// session the way a client does: a
    /// [`NetEvent::Connected`](crate::NetEvent::Connected) for it is the
    /// first event, so one code path spawns every player.
    pub listen: bool,
    /// The session's configuration; clients must agree with it.
    pub config: NetConfig,
    /// Whether the host answers LAN discovery probes, and as what. `None`,
    /// the default, keeps it off every list. Opened by `tick.net.host` beside
    /// the session (or [`advertise`](crate::advertise)); a socket that will
    /// not open is a warning, not a failed host. Native only.
    pub discovery: Option<crate::Advertise>,
}

impl Default for HostOptions {
    fn default() -> Self {
        Self {
            bind: std::net::IpAddr::from([0, 0, 0, 0]),
            udp_port: Some(DEFAULT_UDP_PORT),
            websocket_port: Some(DEFAULT_WEBSOCKET_PORT),
            listen: false,
            config: NetConfig::default(),
            discovery: None,
        }
    }
}

impl HostOptions {
    /// This, with [`bind`](Self::bind) set.
    pub fn with_bind(mut self, bind: std::net::IpAddr) -> Self {
        self.bind = bind;
        self
    }

    /// This, with [`udp_port`](Self::udp_port) set.
    pub fn with_udp_port(mut self, udp_port: Option<u16>) -> Self {
        self.udp_port = udp_port;
        self
    }

    /// This, with [`websocket_port`](Self::websocket_port) set.
    pub fn with_websocket_port(mut self, websocket_port: Option<u16>) -> Self {
        self.websocket_port = websocket_port;
        self
    }

    /// This, with [`listen`](Self::listen) set.
    pub fn with_listen(mut self, listen: bool) -> Self {
        self.listen = listen;
        self
    }

    /// This, with [`config`](Self::config) set.
    pub fn with_config(mut self, config: NetConfig) -> Self {
        self.config = config;
        self
    }

    /// This, with [`discovery`](Self::discovery) set.
    pub fn with_discovery(mut self, discovery: Option<crate::Advertise>) -> Self {
        self.discovery = discovery;
        self
    }
}

/// Why a game could not host or join.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_net::SessionError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Io(..)
///         | E::NoTransport
///         | E::BadAddress(..)
///         | E::Unsupported
///         | E::PayloadTooSmall(..) => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum SessionError {
    /// A socket would not open: the port is taken, or not ours to use.
    Io(std::io::Error),
    /// Hosting with neither a UDP nor a WebSocket port.
    NoTransport,
    /// Not a server address this build can dial: `udp://host:port` or
    /// `ws://host:port` natively, `ws://` or `wss://` in a browser.
    BadAddress(String),
    /// Hosting from a browser, which cannot listen.
    Unsupported,
    /// The transport carries this many bytes a datagram
    /// ([`Transport::max_payload`]), fewer than the [`MIN_DATAGRAM`] a
    /// session needs: a wrapper adds too much to each.
    PayloadTooSmall(usize),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::NoTransport => write!(f, "a host needs a UDP or a WebSocket port"),
            Self::BadAddress(address) => write!(
                f,
                "{address:?} is not a server address this build can reach \
                 (udp://host:port or ws://host:port)"
            ),
            Self::Unsupported => write!(f, "a browser cannot host a session"),
            Self::PayloadTooSmall(max) => write!(
                f,
                "the transport carries {max} bytes a datagram, and a session needs \
                 {MIN_DATAGRAM}"
            ),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<std::io::Error> for SessionError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Opens the sockets `options` name and hosts a session on them, inside
/// [`NetConfig::wrapper`]'s transport if there is one: no datagram is read
/// or sent before it is there. (A WebSocket's own handshake is below it, in
/// the clear.)
#[cfg(not(target_arch = "wasm32"))]
pub fn host(options: &HostOptions) -> Result<Endpoint, SessionError> {
    let mut transports = crate::MultiTransport::new();
    if let Some(port) = options.udp_port {
        let udp = crate::UdpTransport::bind(SocketAddr::new(options.bind, port))?;
        log::info!("hosting on udp://{}", udp.local_socket());
        transports = transports.with(udp);
    }
    if let Some(port) = options.websocket_port {
        let ws = crate::WebSocketServer::bind(SocketAddr::new(options.bind, port))?;
        log::info!("hosting on ws://{}", ws.local_socket());
        transports = transports.with(ws);
    }
    if transports.is_empty() {
        return Err(SessionError::NoTransport);
    }
    host_on(transports, options)
}

/// A browser cannot listen: always [`SessionError::Unsupported`].
#[cfg(target_arch = "wasm32")]
pub fn host(_options: &HostOptions) -> Result<Endpoint, SessionError> {
    Err(SessionError::Unsupported)
}

/// Hosts a session on `transport`, made by hand, with the rest of
/// `options`: its configuration and whether the host plays. The ports and
/// the interface are the transport's own business and are not read; what
/// `discovery` asks for is opened by the caller, as after [`host`].
pub fn host_on(
    transport: impl Transport + 'static,
    options: &HostOptions,
) -> Result<Endpoint, SessionError> {
    let mut endpoint = Endpoint::server(transport, options.config.clone());
    endpoint.check_max_payload()?;
    endpoint.set_host_plays(options.listen);
    Ok(endpoint)
}

/// Joins the server at `server` — `udp://host:port` or `ws://host:port`
/// natively, a `ws://` or `wss://` URL in a browser — inside
/// [`NetConfig::wrapper`]'s transport if there is one, which carries every
/// datagram; a WebSocket starts connecting beneath it at once.
pub fn join(server: &str, config: NetConfig) -> Result<Endpoint, SessionError> {
    let endpoint = dial(server, config)?;
    endpoint.check_max_payload()?;
    Ok(endpoint)
}

fn dial(server: &str, config: NetConfig) -> Result<Endpoint, SessionError> {
    #[cfg(target_arch = "wasm32")]
    {
        if !(server.starts_with("ws://") || server.starts_with("wss://")) {
            return Err(SessionError::BadAddress(server.to_owned()));
        }
        let transport = crate::BrowserWebSocket::connect(server)
            .map_err(|_| SessionError::BadAddress(server.to_owned()))?;
        Ok(Endpoint::client(transport, Address::Server, config))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        match parse(server)? {
            Address::Udp(addr) => {
                let any = if addr.is_ipv4() {
                    "0.0.0.0:0"
                } else {
                    "[::]:0"
                };
                let udp = crate::UdpTransport::bind(any)?;
                Ok(Endpoint::client(udp, Address::Udp(addr), config))
            }
            Address::WebSocket(addr) => {
                let ws = crate::WebSocketClient::connect(addr);
                Ok(Endpoint::client(ws, Address::WebSocket(addr), config))
            }
            _ => Err(SessionError::BadAddress(server.to_owned())),
        }
    }
}

/// `udp://host:port` or `ws://host:port[/]` as the address it names; the
/// host is resolved here (a name may take a DNS lookup).
pub fn parse(server: &str) -> Result<Address, SessionError> {
    let bad = || SessionError::BadAddress(server.to_owned());
    let (scheme, rest) = server.split_once("://").ok_or_else(bad)?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let addr = resolve(rest).ok_or_else(bad)?;
    match scheme {
        "udp" => Ok(Address::Udp(addr)),
        "ws" => Ok(Address::WebSocket(addr)),
        _ => Err(bad()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve(host_port: &str) -> Option<SocketAddr> {
    use std::net::ToSocketAddrs;
    host_port.to_socket_addrs().ok()?.next()
}

#[cfg(target_arch = "wasm32")]
fn resolve(host_port: &str) -> Option<SocketAddr> {
    host_port.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_addresses_parse_by_scheme() {
        assert_eq!(
            parse("udp://127.0.0.1:7777").expect("parses"),
            Address::Udp("127.0.0.1:7777".parse().expect("an address"))
        );
        assert_eq!(
            parse("ws://127.0.0.1:7778/").expect("parses"),
            Address::WebSocket("127.0.0.1:7778".parse().expect("an address"))
        );
        for bad in [
            "127.0.0.1:7777",
            "tcp://127.0.0.1:1",
            "udp://nowhere",
            "udp://",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
