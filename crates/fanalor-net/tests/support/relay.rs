//! A stranger between a client and its server: what the wire shows. The
//! test's root names the network crate `net` and has `sealing` beside this.

use crate::net::{Address, Datagram, Transport};
use crate::sealing;

/// One datagram that went by.
#[derive(Debug, Clone, Copy)]
pub struct Passed {
    /// Its length.
    pub len: usize,
    /// Whether it was sealed, by the end it came from.
    pub sealed: bool,
}

impl Passed {
    fn of(payload: &[u8], end: u8) -> Self {
        Self {
            len: payload.len(),
            sealed: sealing::open(payload).is_some_and(|(from, _)| from == end),
        }
    }
}

/// Stands between a client and a server, passing every datagram on and
/// keeping its length and whether it was sealed.
pub struct Relay<T> {
    to_client: T,
    to_server: T,
    server: Address,
    client: Option<Address>,
    /// What it passed, both ways.
    pub passed: Vec<Passed>,
}

impl<T: Transport> Relay<T> {
    /// Clients join at `to_client`; `to_server` is its own way on.
    pub fn new(to_client: T, to_server: T, server: Address) -> Self {
        Self {
            to_client,
            to_server,
            server,
            client: None,
            passed: Vec::new(),
        }
    }

    /// Where a client joins.
    pub fn door(&self) -> &T {
        &self.to_client
    }

    /// Passes on what has arrived.
    pub fn pump(&mut self) {
        while let Some(Datagram { from, payload }) = self.to_client.recv().expect("reads") {
            self.client = Some(from);
            self.passed.push(Passed::of(&payload, sealing::FROM_CLIENT));
            self.to_server.send(self.server, &payload).expect("sends");
        }
        while let Some(Datagram { payload, .. }) = self.to_server.recv().expect("reads") {
            self.passed.push(Passed::of(&payload, sealing::FROM_SERVER));
            if let Some(client) = self.client {
                self.to_client.send(client, &payload).expect("sends");
            }
        }
    }
}
