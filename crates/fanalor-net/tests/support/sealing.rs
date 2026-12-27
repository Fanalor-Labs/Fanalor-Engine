//! A transport of a game's own, as a test needs one: what an encrypting
//! wrapper does to the traffic, without the cryptography. Every datagram it
//! sends is a mark, which end it is from, a counter, the payload masked with
//! both, and a tag over the lot; one that arrives without them, or from this
//! end's own side, is dropped. The test's root names the network crate
//! `net`.
//!
//! The counter starts at 0 in every session because nothing here is secret.
//! A real one never uses a counter twice under one key: a fresh key for each
//! session, and one for each direction.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::net::{Address, Datagram, SessionRole, Transport, TransportError, WrapContext};

/// What it adds to each datagram: mark, direction, counter, tag.
pub const OVERHEAD: usize = MARK.len() + 1 + 8 + TAG;
const MARK: [u8; 5] = *b"SEAL:";
const TAG: usize = 16;

/// The most datagrams it drops between two updates before it reads no more:
/// a flood of junk costs a tick that much and waits for the next.
pub const MAX_DROPPED: usize = 1024;

/// The direction byte of what a server sends, and of what a client does.
pub const FROM_SERVER: u8 = 0;
pub const FROM_CLIENT: u8 = 1;

/// What the sealing transports of one test did.
#[derive(Debug, Default, Clone)]
pub struct Seen {
    /// The end each was made for, in order.
    pub roles: Vec<SessionRole>,
    /// Datagrams sealed and sent.
    pub sent: u64,
    /// The longest that went out, sealed.
    pub longest: usize,
    /// Sends the transport underneath found too large.
    pub too_large: u64,
    /// Datagrams opened.
    pub opened: u64,
    /// Datagrams dropped for want of a seal.
    pub refused: u64,
}

/// [`Seen`], shared with the transports a wrapper makes.
#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Seen>>);

impl Log {
    /// What was seen so far.
    pub fn seen(&self) -> Seen {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Seen> {
        self.0.lock().expect("no test thread panicked holding it")
    }

    /// The function a game would give `NetConfig::with_wrapper`.
    pub fn wrapper(
        &self,
    ) -> impl Fn(Box<dyn Transport>, &WrapContext) -> Box<dyn Transport> + Send + Sync + 'static
    {
        let log = self.clone();
        move |inner, context: &WrapContext| {
            log.lock().roles.push(context.role);
            Box::new(Sealing {
                inner,
                from: match context.role {
                    SessionRole::Server => FROM_SERVER,
                    SessionRole::Client { .. } => FROM_CLIENT,
                },
                counter: 0,
                dropped: 0,
                log: log.clone(),
            })
        }
    }
}

struct Sealing {
    inner: Box<dyn Transport>,
    /// The direction byte of what this end sends.
    from: u8,
    counter: u64,
    /// Datagrams dropped since the last update.
    dropped: usize,
    log: Log,
}

fn mask(from: u8, counter: u64, bytes: &mut [u8]) {
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte ^= (counter as u8).wrapping_mul(31).wrapping_add(i as u8) ^ 0xA5 ^ from;
    }
}

fn tag(bytes: &[u8]) -> [u8; TAG] {
    let mut hash = 0xcbf2_9ce4_8422_2325_u128;
    for &byte in bytes {
        hash = (hash ^ u128::from(byte)).wrapping_mul(0x0100_0000_0000_0000_013B);
    }
    hash.to_le_bytes()
}

/// What `bytes`, as they are on the wire, hold and which end sealed them —
/// if one did.
pub fn open(bytes: &[u8]) -> Option<(u8, Vec<u8>)> {
    let (body, said) = bytes.split_at_checked(bytes.len().checked_sub(TAG)?)?;
    let rest = body.strip_prefix(&MARK)?;
    let (&from, rest) = rest.split_first()?;
    let (counter, payload) = rest.split_first_chunk::<8>()?;
    if tag(body) != said {
        return None;
    }
    let mut payload = payload.to_vec();
    mask(from, u64::from_le_bytes(*counter), &mut payload);
    Some((from, payload))
}

impl Transport for Sealing {
    fn update(&mut self, now: Duration) -> Result<(), TransportError> {
        self.dropped = 0;
        self.inner.update(now)
    }

    fn send(&mut self, to: Address, payload: &[u8]) -> Result<(), TransportError> {
        self.counter += 1;
        let mut out = MARK.to_vec();
        out.push(self.from);
        out.extend(self.counter.to_le_bytes());
        let at = out.len();
        out.extend(payload);
        mask(self.from, self.counter, &mut out[at..]);
        out.extend(tag(&out));
        let result = self.inner.send(to, &out);
        let mut log = self.log.lock();
        match &result {
            Err(TransportError::TooLarge(_)) => log.too_large += 1,
            _ => {
                log.sent += 1;
                log.longest = log.longest.max(out.len());
            }
        }
        result
    }

    fn recv(&mut self) -> Result<Option<Datagram>, TransportError> {
        while self.dropped < MAX_DROPPED {
            let Some(datagram) = self.inner.recv()? else {
                break;
            };
            match open(&datagram.payload) {
                // Its own datagram sent back at it is no peer's.
                Some((from, payload)) if from != self.from => {
                    self.log.lock().opened += 1;
                    return Ok(Some(Datagram {
                        from: datagram.from,
                        payload,
                    }));
                }
                _ => {
                    self.dropped += 1;
                    self.log.lock().refused += 1;
                }
            }
        }
        Ok(None)
    }

    fn reaches(&self, to: Address) -> bool {
        self.inner.reaches(to)
    }

    fn local_addr(&self) -> Option<Address> {
        self.inner.local_addr()
    }

    fn local_addrs(&self) -> Vec<Address> {
        self.inner.local_addrs()
    }

    fn take_closed(&mut self) -> Option<Address> {
        self.inner.take_closed()
    }

    fn close(&mut self, peer: Address) {
        self.inner.close(peer)
    }

    fn max_payload(&self) -> usize {
        self.inner.max_payload().saturating_sub(OVERHEAD)
    }
}
