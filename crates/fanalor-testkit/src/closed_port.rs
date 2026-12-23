//! A loopback port that refuses connections for as long as a test holds it.
//!
//! "Bind port 0, read the port, drop the listener" does not give a test a
//! port nothing listens on: the moment the listener is dropped the port is
//! free, and the next `bind(0)` anywhere on the machine — another test in
//! the same binary starting its own server — may be handed the very same
//! port, which is then listening by the time the test connects (seen on
//! Windows CI: `fanalor-bridge`'s own test connected to its sibling's
//! server).
//!
//! A [`ClosedPort`] instead keeps a TCP socket *bound* to the port and never
//! calls `listen` on it. The port is taken — no other socket can bind it, so
//! no server can appear there — and a connection to it is refused, as one to
//! a port no program has open is. That holds on both systems the CI runs:
//!
//! - **Linux**: the socket is bound without `SO_REUSEADDR`, so no later bind
//!   of the port succeeds, with or without that option (`std` sets it on
//!   every `TcpListener`). A bound socket that is not listening answers a
//!   SYN with a reset: `ECONNREFUSED`. `connect` never picks a port that a
//!   `bind` took as its own source port, so a test cannot connect to itself.
//! - **Windows**: a second bind of a bound port fails with
//!   `WSAEADDRINUSE` unless it asks for `SO_REUSEADDR`, which `std` never
//!   does there. A connection to it is refused, or still being retried
//!   when a short connect timeout ends: an error either way.

use std::net::{Ipv4Addr, SocketAddr};

use socket2::{Domain, Protocol, Socket, Type};

/// A port on `127.0.0.1` that nothing listens on and nothing can, until
/// this is dropped. See the [module](self) for why a dropped listener's
/// port is not one.
#[derive(Debug)]
pub struct ClosedPort {
    /// Bound, never listening: what keeps the port taken.
    _socket: Socket,
    port: u16,
}

impl ClosedPort {
    /// A free port, taken. `Err` only when the system has no socket or no
    /// port to give.
    pub fn new() -> std::io::Result<Self> {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
        // Explicitly off: a socket of either system starts without it, and
        // with it Linux would let another `SO_REUSEADDR` socket share the
        // port.
        socket.set_reuse_address(false)?;
        socket.bind(&SocketAddr::from((Ipv4Addr::LOCALHOST, 0)).into())?;
        let port = socket
            .local_addr()?
            .as_socket()
            .map(|address| address.port())
            .ok_or_else(|| std::io::Error::other("an IPv4 socket with no IPv4 address"))?;
        Ok(Self {
            _socket: socket,
            port,
        })
    }

    /// The port: connecting to it on `127.0.0.1` is refused.
    pub fn port(&self) -> u16 {
        self.port
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    #[test]
    fn a_closed_port_refuses_connections_and_cannot_be_listened_on() {
        let closed = ClosedPort::new().expect("a port");
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, closed.port()));
        assert!(TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_err());
        // What a server started on it meets: the port is taken.
        assert!(TcpListener::bind(address).is_err());
    }
}
