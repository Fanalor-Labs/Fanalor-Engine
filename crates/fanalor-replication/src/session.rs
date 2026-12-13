//! Replication for one session: the server's half or a client's.

use crate::{ReplicationClient, ReplicationServer};

/// Replication for one session: the server's half or a client's.
pub enum Replication {
    /// This end hosts: it sends snapshots.
    Server(Box<ReplicationServer>),
    /// This end joined: it applies them.
    Client(Box<ReplicationClient>),
}

impl Replication {
    /// The server's half, if this end hosts.
    pub fn server(&self) -> Option<&ReplicationServer> {
        match self {
            Self::Server(server) => Some(server),
            Self::Client(_) => None,
        }
    }

    /// The server's half, mutably.
    pub fn server_mut(&mut self) -> Option<&mut ReplicationServer> {
        match self {
            Self::Server(server) => Some(server),
            Self::Client(_) => None,
        }
    }

    /// The client's half, if this end joined.
    pub fn client(&self) -> Option<&ReplicationClient> {
        match self {
            Self::Client(client) => Some(client),
            Self::Server(_) => None,
        }
    }

    /// The client's half, mutably.
    pub fn client_mut(&mut self) -> Option<&mut ReplicationClient> {
        match self {
            Self::Client(client) => Some(client),
            Self::Server(_) => None,
        }
    }
}
