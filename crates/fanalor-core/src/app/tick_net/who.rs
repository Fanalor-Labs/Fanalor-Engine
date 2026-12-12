//! A peer named as this end's session sees it, for a game's log and words.

use fanalor_net::PeerId;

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
    ///   "the host" — and still in the frame its own player leaves, which
    ///   ends its playing ([`stop`](Self::stop), or
    ///   [`Endpoint::set_host_plays`](fanalor_net::Endpoint::set_host_plays)
    ///   turned off), for the log line that says so; a server whose host
    ///   played once stays the host for the rest of its session;
    /// - a dedicated server, and to a client: "the server".
    ///
    /// Any other peer is a client, and is "peer N" on every end, this
    /// client's own number included: the server numbers them, so the
    /// number is the one name every end of the session shares, and a line
    /// in one end's log can be matched with another's.
    pub fn who(&self, peer: PeerId) -> String {
        if peer != PeerId::SERVER {
            return peer.to_string();
        }
        match &self.endpoint {
            None => "the player".to_owned(),
            Some(endpoint) if endpoint.host_plays() || self.host_played => "the host".to_owned(),
            Some(_) => "the server".to_owned(),
        }
    }
}
