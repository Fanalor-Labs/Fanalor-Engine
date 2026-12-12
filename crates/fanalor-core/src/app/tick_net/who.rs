//! A peer named as this end's session sees it, for a game's log and words.

use fanalor_net::{Endpoint, NetEvent, PeerId};

use super::Net;

impl Net {
    /// `peer` named as this end's session sees it.
    ///
    /// [`PeerId::SERVER`] is three things: the player a game alone plays
    /// as, a listen server's own player, and a client's server — so its
    /// `Display` ("the server") is right only for the last. This names it
    /// by the session:
    ///
    /// - alone, no session: "the player";
    /// - a listen server ([`is_listen_server`](Self::is_listen_server)):
    ///   "the host" — while its own player plays, in the frame that
    ///   delivers its join or its leave (both, if one frame holds both),
    ///   and until a frame after the leave; then "the server";
    /// - a dedicated server, and to a client: "the server". To a listen
    ///   server's clients too: a client's session does not know whether its
    ///   server plays, so the host's own player is "the host" on the host
    ///   and "the server" on its clients.
    ///
    /// Any other peer is a client, and is "peer N" on every end, this
    /// client's own number included: the server numbers them, so a
    /// client's lines in different ends' logs can be matched by its
    /// number. The host's cannot yet, as above.
    pub fn who(&self, peer: PeerId) -> String {
        if peer != PeerId::SERVER {
            return peer.to_string();
        }
        match &self.endpoint {
            None => "the player".to_owned(),
            Some(endpoint) if self.host_is_playing(endpoint) => "the host".to_owned(),
            Some(_) => "the server".to_owned(),
        }
    }

    /// Whether `endpoint`, this session, is a server whose host plays as
    /// [`who`](Self::who) counts it.
    fn host_is_playing(&self, endpoint: &Endpoint) -> bool {
        let joins_or_leaves = endpoint.events().iter().any(|event| {
            matches!(
                event,
                NetEvent::Connected(PeerId::SERVER)
                    | NetEvent::Disconnected {
                        peer: PeerId::SERVER,
                        ..
                    }
            )
        });
        endpoint.is_server()
            && (endpoint.host_plays() || self.host_played.contains(&true) || joins_or_leaves)
    }
}
