### Added

- **A game can put a transport of its own around the engine's sockets,
  the dedicated server's included** (#269, decision d167).
  `NetConfig::with_wrapper` takes a function from one `Box<dyn Transport>`
  to another — one that encrypts, say — told whether it is the server's
  end or a client's, and every session made with that configuration goes
  through it: `tick.net.host` and `join`, a listen
  server, the lobby screen, `fanalor_server::Server`, and the whole
  command line of `fanalor_server::cli::main`. The engine still opens the
  ports, so every flag, the port file and LAN discovery work as before,
  and every datagram of the session is wrapped. A WebSocket's opening
  handshake and the answers to LAN probes are not: they stay in the clear
  (`--discovery off` turns the second off).
- `Transport::max_payload`: how many bytes a transport carries in one
  datagram, `MAX_DATAGRAM` (1200) unless it says fewer. A wrapper that
  adds 30 bytes answers 1170, and packets are filled to that. It may go
  down to the new `MIN_DATAGRAM` (1050); below it, hosting and joining
  fail with `SessionError::PayloadTooSmall`. The two ends need not agree,
  and a 0.6.3 game still plays with a 0.6.0–0.6.2 one (#269).
- `Server::new_on` and `Server::open_on`, `tick.net.host_transport` and
  `fanalor_net::host_on`: host on a transport already made, with every
  other option — lobby, tick rate, LAN discovery, the host's own player —
  as on the engine's sockets (#269).

### Changed

- A session advertised on the LAN from a transport with neither a UDP nor
  a WebSocket address logs a warning: nobody can join it from the list
  (#269).

### Fixed

- A packet that a transport refuses as too large is a warning, once,
  rather than a line at the `debug` level: its messages were sent again
  the same way and never arrived (#269).
