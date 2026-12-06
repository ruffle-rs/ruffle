//! A client connection: one identity, a session with the server, sessions
//! with peers, and the startup handshakes that open them (RFC 7016 section
//! 2.3.2 onwards, RFC 7425 sections 4.3 to 4.6 and 5.3).

use crate::Millis;
use crate::amf0::{self, Value};
use crate::crypto::{self, DEFAULT_PACKET_KEY, DhKey};
use crate::group::{Group, GroupId};
use crate::session::{FlowMessage, Session, SessionConfig};
use crate::util::{Reader, hex, put_chunk, put_u16, put_u32, put_vlu, put_vlu_bytes};
use std::collections::{BTreeMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// The metadata of a flow carrying a connection's commands: "TC", a stream
/// id follows, stream 0.
pub const CONNECTION_FLOW: &[u8] = b"\x00TC\x04\x00";

/// A handshake that hasn't finished this long after it began is given up, as
/// in AIR.
const HANDSHAKE_LIFE: Millis = 95_000;
/// The wait before a hello or keying message is repeated grows by this much
/// each time.
const HELLO_INTERVAL: Millis = 1_500;
/// A cookie handed to an initiator is good for this long.
const COOKIE_LIFE: Millis = 95_000;
/// The most cookies kept at once; past it, the oldest is forgotten.
pub const MAX_COOKIES: usize = 64;
/// The most sessions open at once. A peer's handshake past it is ignored.
pub const MAX_SESSIONS: usize = 128;
/// The most handshakes this end runs at once.
pub const MAX_HANDSHAKES: usize = 64;
/// The most addresses one handshake sends hellos to.
pub const MAX_HANDSHAKE_ADDRESSES: usize = 8;

/// A random source failed to give any bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomError;

impl std::fmt::Display for RandomError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the random source failed")
    }
}

impl std::error::Error for RandomError {}

/// A source of cryptographically strong random bytes. It fills the whole
/// slice, or fails; when it fails, whatever needed the bytes is not done.
pub type Random = Box<dyn FnMut(&mut [u8]) -> Result<(), RandomError> + Send>;

pub struct Config {
    /// The whole address, as given to `NetConnection.connect`.
    pub url: String,
    /// The part of the address after the host: the application's name.
    pub app: String,
    pub swf_url: String,
    pub page_url: String,
    pub flash_version: String,
    /// The addresses this end can be reached at directly, told to the
    /// server so it can pass them to peers.
    pub local_addresses: Vec<SocketAddr>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The server accepted the connection; `info` is what it answered.
    Connected {
        info: Value,
    },
    /// The server refused the connection.
    Rejected {
        info: Value,
    },
    /// The server never answered.
    Failed,
    /// The session with the server ended.
    Closed,
    /// A session with a peer opened.
    PeerOpened {
        session: u32,
        peer_id: [u8; 32],
        /// Whether this end started it.
        initiator: bool,
    },
    PeerClosed {
        session: u32,
        peer_id: [u8; 32],
    },
    /// A peer could not be reached.
    PeerFailed {
        peer_id: [u8; 32],
    },
    /// This end is in a group.
    GroupJoined {
        group: GroupId,
    },
    /// A member of a group became a neighbor.
    NeighborConnected {
        group: GroupId,
        peer_id: [u8; 32],
    },
    NeighborDisconnected {
        group: GroupId,
        peer_id: [u8; 32],
    },
    /// A neighbor sent a value to this end: AMF0, which from Flash Player
    /// is the marker that switches to AMF3 and then the value in AMF3.
    GroupMessage {
        group: GroupId,
        from: [u8; 32],
        data: Vec<u8>,
    },
    /// A message on a flow the connection itself has no use for.
    Message {
        session: u32,
        message: FlowMessage,
    },
}

enum Target {
    Server,
    Peer([u8; 32]),
}

/// An initiator handshake in progress.
struct Handshake {
    tag: [u8; 16],
    target: Target,
    /// The endpoint discriminator sent in the hello.
    discriminator: Vec<u8>,
    addresses: Vec<SocketAddr>,
    tries: u32,
    next_try: Millis,
    /// When the handshake is given up.
    deadline: Millis,
    keying: Option<Keying>,
}

/// The second half of an initiator handshake: the keying message is out.
struct Keying {
    near_id: u32,
    address: SocketAddr,
    /// This end's keying component.
    component: Vec<u8>,
    /// The far end's static public key, when its certificate has one.
    far_static_key: Option<Vec<u8>>,
    datagram: Vec<u8>,
}

/// A cookie handed out as a responder, and the answer it led to.
struct Cookie {
    value: [u8; 64],
    issued: Millis,
    /// The keying answer already sent for this cookie, to repeat if the
    /// initiator asks again.
    answer: Option<(SocketAddr, Vec<u8>)>,
}

pub struct Connection {
    pub(crate) config: Config,
    random: Random,
    key: DhKey,
    /// This end's certificate: one option, its static public key.
    certificate: Vec<u8>,
    peer_id: [u8; 32],
    pub(crate) server_address: SocketAddr,
    /// The fingerprint of the server's certificate, once it has shown it.
    server_peer_id: Option<[u8; 32]>,
    server: Option<u32>,
    /// The flow commands to the server go out on.
    command_flow: Option<u64>,
    /// The server's flow commands come in on, which new flows answer.
    server_flow: Option<u64>,
    connected: bool,
    sessions: BTreeMap<u32, Session>,
    handshakes: Vec<Handshake>,
    cookies: VecDeque<Cookie>,
    /// Where received datagrams are decrypted, kept to reuse its memory.
    buffer: Vec<u8>,
    out: VecDeque<(SocketAddr, Vec<u8>)>,
    pub(crate) events: VecDeque<Event>,
    pub(crate) groups: Vec<Group>,
}

/// Walks a list of options (RFC 7016 section 2.1.3), giving each one's type
/// and value. Markers, which have no length, are skipped.
fn options(data: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    let mut reader = Reader::new(data);
    std::iter::from_fn(move || reader.vlu_bytes()).filter_map(|option| {
        let mut option = Reader::new(option);
        Some((option.vlu()?, option.rest()))
    })
}

/// The public key of an option that holds a group number and a key, if it
/// is in group 2.
fn group_2_key(value: &[u8]) -> Option<Vec<u8>> {
    let mut reader = Reader::new(value);
    (reader.vlu()? == 2).then(|| reader.rest().to_vec())
}

/// An address as peers and the server exchange them: a byte saying which
/// kind and family, the address, the port.
pub(crate) fn read_address(reader: &mut Reader<'_>) -> Option<(u8, SocketAddr)> {
    let kind = reader.u8()?;
    let ip = if kind & 0x80 != 0 {
        let bytes: [u8; 16] = reader.bytes(16)?.try_into().ok()?;
        IpAddr::V6(Ipv6Addr::from(bytes))
    } else {
        let bytes: [u8; 4] = reader.bytes(4)?.try_into().ok()?;
        IpAddr::V4(Ipv4Addr::from(bytes))
    };
    Some((kind & 0x7f, SocketAddr::new(ip, reader.u16()?)))
}

/// Whether an address can be a peer's: a unicast address with a port. Any
/// such address the server points at is tried, LAN and loopback ones
/// included, as Flash Player does: that is how two players behind one NAT,
/// or on one machine, reach each other.
fn is_unicast(address: SocketAddr) -> bool {
    let ip = address.ip().to_canonical();
    address.port() != 0
        && !ip.is_unspecified()
        && !ip.is_multicast()
        && ip != IpAddr::V4(Ipv4Addr::BROADCAST)
}

impl Connection {
    /// Starts connecting to the server at `server_address`. Fails only if
    /// `random` does.
    pub fn new(
        config: Config,
        server_address: SocketAddr,
        mut random: Random,
        now: Millis,
    ) -> Result<Self, RandomError> {
        let mut seed = [0u8; 128];
        random(&mut seed)?;
        let key = DhKey::new(&seed);

        // The certificate is a single option: a static public key in group 2.
        let mut certificate = vec![];
        put_vlu(&mut certificate, key.public.len() as u64 + 2);
        certificate.extend_from_slice(&[0x1d, 0x02]);
        certificate.extend_from_slice(&key.public);
        let peer_id = crypto::sha256(&certificate);

        // The server is found by the address being connected to.
        let mut discriminator = vec![];
        put_vlu(&mut discriminator, config.url.len() as u64 + 1);
        discriminator.push(0x0a);
        discriminator.extend_from_slice(config.url.as_bytes());

        let mut connection = Self {
            config,
            random,
            key,
            certificate,
            peer_id,
            server_address,
            server_peer_id: None,
            server: None,
            command_flow: None,
            server_flow: None,
            connected: false,
            sessions: BTreeMap::new(),
            handshakes: vec![],
            cookies: VecDeque::new(),
            buffer: vec![],
            out: VecDeque::new(),
            events: VecDeque::new(),
            groups: vec![],
        };
        connection.start_handshake(Target::Server, discriminator, vec![server_address], now)?;
        Ok(connection)
    }

    /// This end's peer id: the fingerprint of its certificate.
    pub fn peer_id(&self) -> [u8; 32] {
        self.peer_id
    }

    /// The server's peer id: the fingerprint of its certificate.
    pub fn far_id(&self) -> Option<[u8; 32]> {
        self.server_peer_id
    }

    /// The two secret nonces of the session with the server: this end's,
    /// then the server's.
    pub fn server_nonces(&self) -> Option<([u8; 32], [u8; 32])> {
        self.session_nonces(self.server?)
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// The session with the server, once it is open.
    pub fn server_session(&self) -> Option<u32> {
        self.server
    }

    /// A session's two secret nonces: this end's, then the far end's.
    pub fn session_nonces(&self, session: u32) -> Option<([u8; 32], [u8; 32])> {
        let session = self.sessions.get(&session)?;
        Some((session.near_nonce, session.far_nonce))
    }

    /// The peer at the far end of a session, if it is one.
    pub fn session_peer(&self, session: u32) -> Option<[u8; 32]> {
        self.sessions.get(&session)?.peer_id
    }

    /// Where a session's far end is.
    pub fn session_address(&self, session: u32) -> Option<SocketAddr> {
        Some(self.sessions.get(&session)?.address)
    }

    /// The server's command flow, which flows opened towards it answer.
    pub fn server_flow(&self) -> Option<u64> {
        self.server_flow
    }

    pub fn poll_transmit(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.out.pop_front()
    }

    pub fn poll_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    /// When `handle_timeout` next has something to do: never before `now`.
    pub fn next_timeout(&self, now: Millis) -> Millis {
        let handshakes = self.handshakes.iter().map(|handshake| handshake.next_try);
        let sessions = self.sessions.values().map(Session::next_deadline);
        let cookies = self
            .cookies
            .front()
            .map(|cookie| cookie.issued.saturating_add(COOKIE_LIFE));
        handshakes
            .chain(sessions)
            .chain(cookies)
            .chain(self.group_deadline())
            .min()
            .unwrap_or(Millis::MAX)
            .max(now)
    }

    fn random_bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut bytes = [0u8; N];
        match (self.random)(&mut bytes) {
            Ok(()) => Some(bytes),
            Err(RandomError) => {
                tracing::warn!("the random source failed");
                None
            }
        }
    }

    fn new_session_id(&mut self) -> Option<u32> {
        loop {
            let id = u32::from_be_bytes(self.random_bytes()?);
            let taken = self.sessions.contains_key(&id)
                || self.handshakes.iter().any(|handshake| {
                    handshake
                        .keying
                        .as_ref()
                        .is_some_and(|keying| keying.near_id == id)
                });
            if id != 0 && !taken {
                return Some(id);
            }
        }
    }

    /// Sends a startup packet: one chunk under the default key.
    fn send_startup(
        &mut self,
        to: SocketAddr,
        session_id: u32,
        kind: u8,
        payload: &[u8],
        now: Millis,
    ) -> Vec<u8> {
        let mut packet = vec![0x0b];
        put_u16(&mut packet, (now / 4) as u16);
        put_chunk(&mut packet, kind, payload);
        let datagram = DEFAULT_PACKET_KEY.seal(session_id, &packet);
        self.out.push_back((to, datagram.clone()));
        datagram
    }

    fn start_handshake(
        &mut self,
        target: Target,
        discriminator: Vec<u8>,
        mut addresses: Vec<SocketAddr>,
        now: Millis,
    ) -> Result<(), RandomError> {
        let tag = self.random_bytes().ok_or(RandomError)?;
        addresses.truncate(MAX_HANDSHAKE_ADDRESSES);
        self.handshakes.push(Handshake {
            tag,
            target,
            discriminator,
            addresses,
            tries: 0,
            next_try: now,
            deadline: now.saturating_add(HANDSHAKE_LIFE),
            keying: None,
        });
        self.handle_timeout(now);
        Ok(())
    }

    /// Opens a session with a peer, through the server and at any
    /// addresses already known for it.
    pub fn connect_peer(&mut self, peer_id: [u8; 32], addresses: &[SocketAddr], now: Millis) {
        let known = self
            .sessions
            .values()
            .any(|session| session.peer_id == Some(peer_id))
            || self
                .handshakes
                .iter()
                .any(|handshake| matches!(handshake.target, Target::Peer(id) if id == peer_id));
        if known || peer_id == self.peer_id {
            return;
        }
        if self.handshakes.len() >= MAX_HANDSHAKES {
            tracing::debug!("too many handshakes, peer {} not sought", hex(&peer_id));
            self.events.push_back(Event::PeerFailed { peer_id });
            return;
        }
        // A peer is found by its fingerprint.
        let mut discriminator = vec![0x21, 0x0f];
        discriminator.extend_from_slice(&peer_id);
        let mut all = vec![self.server_address];
        all.extend_from_slice(addresses);
        if self
            .start_handshake(Target::Peer(peer_id), discriminator, all, now)
            .is_err()
        {
            self.events.push_back(Event::PeerFailed { peer_id });
        }
    }

    /// Opens a sending flow in a session.
    pub fn open_flow(
        &mut self,
        session: u32,
        signature: &[u8],
        association: Option<u64>,
    ) -> Option<u64> {
        Some(
            self.sessions
                .get_mut(&session)?
                .open_flow(signature, association),
        )
    }

    /// Queues a message on a flow and sends what can go now.
    pub fn send(&mut self, session: u32, flow: u64, message: &[u8], now: Millis) {
        if let Some(session) = self.sessions.get_mut(&session) {
            session.send(flow, message);
            session.transmit(now, &mut self.out);
        }
    }

    pub fn close_flow(&mut self, session: u32, flow: u64, now: Millis) {
        if let Some(session) = self.sessions.get_mut(&session) {
            session.close_flow(flow);
            session.transmit(now, &mut self.out);
        }
    }

    /// Closes every session.
    pub fn close(&mut self, now: Millis) {
        for session in self.sessions.values_mut() {
            session.close();
            session.transmit(now, &mut self.out);
        }
        self.sessions.clear();
        self.groups.clear();
        self.handshakes.clear();
        self.server = None;
        self.connected = false;
    }

    pub fn handle_timeout(&mut self, now: Millis) {
        // Hellos and keying messages are repeated until answered.
        let mut index = 0;
        while index < self.handshakes.len() {
            let handshake = &mut self.handshakes[index];
            if now < handshake.next_try {
                index += 1;
                continue;
            }
            if now >= handshake.deadline {
                let handshake = self.handshakes.remove(index);
                match handshake.target {
                    Target::Server => self.events.push_back(Event::Failed),
                    Target::Peer(peer_id) => {
                        self.group_peer_failed(peer_id);
                        self.events.push_back(Event::PeerFailed { peer_id });
                    }
                }
                continue;
            }
            handshake.tries += 1;
            handshake.next_try = now
                .saturating_add(HELLO_INTERVAL * Millis::from(handshake.tries))
                .min(handshake.deadline);
            if let Some(keying) = &handshake.keying {
                self.out
                    .push_back((keying.address, keying.datagram.clone()));
            } else {
                let mut payload = vec![];
                put_vlu_bytes(&mut payload, &handshake.discriminator);
                payload.extend_from_slice(&handshake.tag);
                let addresses = handshake.addresses.clone();
                for address in addresses {
                    self.send_startup(address, 0, 0x30, &payload, now);
                }
            }
            index += 1;
        }

        while self
            .cookies
            .front()
            .is_some_and(|cookie| now.saturating_sub(cookie.issued) >= COOKIE_LIFE)
        {
            self.cookies.pop_front();
        }
        self.group_timer(now);

        let mut dead = vec![];
        for (&id, session) in &mut self.sessions {
            session.transmit(now, &mut self.out);
            if session.is_dead(now) || (session.closed && !session.has_work()) {
                dead.push(id);
            }
        }
        for id in dead {
            self.drop_session(id);
        }
    }

    fn drop_session(&mut self, id: u32) {
        let Some(session) = self.sessions.remove(&id) else {
            return;
        };
        if self.server == Some(id) {
            self.server = None;
            self.connected = false;
            self.events.push_back(Event::Closed);
        } else if let Some(peer_id) = session.peer_id {
            self.group_neighbor_gone(id, None);
            self.events.push_back(Event::PeerClosed {
                session: id,
                peer_id,
            });
        }
    }

    pub fn handle_datagram(&mut self, from: SocketAddr, datagram: &[u8], now: Millis) {
        let Some(session_id) = crypto::session_id(datagram) else {
            tracing::trace!("a datagram from {from} is too short, dropped");
            return;
        };
        let mut buffer = std::mem::take(&mut self.buffer);
        if session_id != 0
            && let Some(session) = self.sessions.get_mut(&session_id)
        {
            if let Some(packet) = session.open_into(datagram, &mut buffer)
                && let Some(received) = session.receive(packet, from, now)
            {
                session.transmit(now, &mut self.out);
                self.received(session_id, received, now);
            } else {
                // Most likely a repeat of the keying answer, under the default key.
                tracing::trace!("session {session_id:08x}: a datagram from {from} dropped");
            }
        } else {
            // Anything else is part of a handshake, under the default key.
            match DEFAULT_PACKET_KEY.open_into(datagram, &mut buffer) {
                Some(packet) => self.startup(from, session_id, packet, now),
                None => tracing::trace!("a startup datagram from {from} dropped"),
            }
        }
        self.buffer = buffer;
    }

    /// What came in on a session.
    fn received(&mut self, session_id: u32, received: crate::session::Received, now: Millis) {
        let is_server = self.server == Some(session_id);
        if is_server {
            for payload in received.introductions {
                self.introduction(&payload, now);
            }
        } else if !received.introductions.is_empty() {
            tracing::debug!("session {session_id:08x}: an introduction from a peer, ignored");
        }
        for message in received.messages {
            if is_server && *message.signature == *CONNECTION_FLOW {
                self.server_command(session_id, message, now);
            } else if let Some(message) = self.group_message(session_id, message, now) {
                self.events.push_back(Event::Message {
                    session: session_id,
                    message,
                });
            }
        }
        for flow in received.finished_flows {
            self.group_neighbor_gone(session_id, Some(flow));
        }
        if received.closed {
            self.drop_session(session_id);
        }
    }

    /// A packet under the default key: one startup chunk.
    fn startup(&mut self, from: SocketAddr, session_id: u32, packet: &[u8], now: Millis) {
        let mut reader = Reader::new(packet);
        let (Some(flags), Some(_time)) = (reader.u8(), reader.u16()) else {
            return;
        };
        if flags & 0x04 != 0 && reader.u16().is_none() {
            return;
        }
        let (Some(kind), Some(len)) = (reader.u8(), reader.u16()) else {
            return;
        };
        let Some(payload) = reader.bytes(usize::from(len)) else {
            tracing::debug!("startup chunk {kind:02x} from {from} is cut short");
            return;
        };
        let handled = match kind {
            0x30 => self.hello(from, payload, now),
            0x70 => self.hello_answer(from, payload, now),
            0x71 => self.redirect(from, payload, now),
            0x38 => self.keying(from, payload, now),
            0x78 => self.keying_answer(from, session_id, payload, now),
            _ => None,
        };
        if handled.is_none() {
            tracing::debug!(
                "startup chunk {kind:02x} from {from} not used: {}",
                hex(payload)
            );
        }
    }

    /// The answer to a hello: a cookie and the far end's certificate. This
    /// end answers with its keying message.
    fn hello_answer(&mut self, from: SocketAddr, payload: &[u8], now: Millis) -> Option<()> {
        let mut reader = Reader::new(payload);
        let tag = reader.vlu_bytes()?;
        let cookie = reader.vlu_bytes()?;
        let far_certificate = reader.rest();

        let index = self
            .handshakes
            .iter()
            .position(|handshake| handshake.tag == tag)?;
        if self.handshakes[index].keying.is_some() {
            // Another address of the same far end answered too.
            return Some(());
        }

        let mut far_static_key = None;
        if matches!(self.handshakes[index].target, Target::Server) {
            self.server_peer_id = Some(crypto::sha256(far_certificate));
        }
        if let Target::Peer(peer_id) = self.handshakes[index].target {
            if crypto::sha256(far_certificate) != peer_id {
                return None;
            }
            far_static_key = Some(
                options(far_certificate)
                    .find(|&(kind, _)| kind == 0x1d)
                    .and_then(|(_, value)| group_2_key(value))?,
            );
        }

        // This end's keying component: its static key's group, 64 bytes of
        // extra randomness, no packet HMAC, no session sequence numbers.
        let mut component = vec![0x02, 0x1d, 0x02, 0x41, 0x0e];
        component.extend_from_slice(&self.random_bytes::<64>()?);
        component.extend_from_slice(&[0x03, 0x1a, 0x00, 0x00, 0x02, 0x1e, 0x00]);

        let near_id = self.new_session_id()?;
        let mut message = vec![];
        put_u32(&mut message, near_id);
        put_vlu_bytes(&mut message, cookie);
        put_vlu_bytes(&mut message, &self.certificate);
        put_vlu_bytes(&mut message, &component);
        message.push(b'X');
        let datagram = self.send_startup(from, 0, 0x38, &message, now);

        let handshake = &mut self.handshakes[index];
        handshake.tries = 1;
        handshake.next_try = now.saturating_add(HELLO_INTERVAL).min(handshake.deadline);
        handshake.keying = Some(Keying {
            near_id,
            address: from,
            component,
            far_static_key,
            datagram,
        });
        Some(())
    }

    /// The answer to this end's keying message: the far end's session id and
    /// keying component. The session is open.
    fn keying_answer(
        &mut self,
        from: SocketAddr,
        session_id: u32,
        payload: &[u8],
        now: Millis,
    ) -> Option<()> {
        let index = self.handshakes.iter().position(|handshake| {
            handshake
                .keying
                .as_ref()
                .is_some_and(|keying| keying.near_id == session_id)
        })?;
        let mut reader = Reader::new(payload);
        let far_id = reader.u32()?;
        let far_component = reader.vlu_bytes()?;

        let keying = self.handshakes[index].keying.as_ref()?;
        // The far end's public key is the one in its certificate, or failing
        // that the one it sends for this session alone.
        let far_key = match &keying.far_static_key {
            Some(key) => key.clone(),
            None => options(far_component)
                .find(|&(kind, _)| kind == 0x0d)
                .and_then(|(_, value)| group_2_key(value))?,
        };
        let secret = self.key.shared_secret(&far_key)?;
        let (encrypt, decrypt) = crypto::session_keys(&secret, &keying.component, far_component);

        let handshake = self.handshakes.remove(index);
        let keying = handshake.keying?;
        let peer_id = match handshake.target {
            Target::Server => None,
            Target::Peer(peer_id) => Some(peer_id),
        };
        let session = Session::new(
            SessionConfig {
                near_id: keying.near_id,
                far_id,
                address: from,
                encrypt,
                decrypt,
                responder: false,
                peer_id,
                near_nonce: crypto::hmac_sha256(&secret, &keying.component),
                far_nonce: crypto::hmac_sha256(&secret, far_component),
            },
            now,
        );
        self.sessions.insert(keying.near_id, session);

        match peer_id {
            None => {
                self.server = Some(keying.near_id);
                self.send_connect(now);
            }
            Some(peer_id) => {
                self.events.push_back(Event::PeerOpened {
                    session: keying.near_id,
                    peer_id,
                    initiator: true,
                });
                self.group_peer_opened(keying.near_id, peer_id, true, now);
            }
        }
        Some(())
    }

    /// The server pointing at other addresses to try for a hello.
    fn redirect(&mut self, from: SocketAddr, payload: &[u8], now: Millis) -> Option<()> {
        // Only the server redirects; anyone else could aim this end's hellos
        // at whatever address it liked.
        if from != self.server_address {
            return None;
        }
        let mut reader = Reader::new(payload);
        let tag = reader.vlu_bytes()?;
        let index = self
            .handshakes
            .iter()
            .position(|handshake| handshake.tag == tag)?;
        if self.handshakes[index].keying.is_some() {
            return Some(());
        }
        let mut hello = vec![];
        put_vlu_bytes(&mut hello, &self.handshakes[index].discriminator);
        hello.extend_from_slice(tag);
        while let Some((kind, address)) = read_address(&mut reader) {
            let addresses = &mut self.handshakes[index].addresses;
            if addresses.contains(&address) {
                continue;
            }
            if addresses.len() >= MAX_HANDSHAKE_ADDRESSES {
                tracing::debug!("redirected to too many addresses, the rest ignored");
                break;
            }
            if !is_unicast(address) {
                tracing::debug!("redirected to {address} (kind {kind}), which is not tried");
                continue;
            }
            tracing::debug!("redirected to {address} (kind {kind})");
            addresses.push(address);
            self.send_startup(address, 0, 0x30, &hello, now);
        }
        Some(())
    }

    /// The server passing on a peer's hello for this end: where the peer
    /// is, and the tag it used. Answering it directly opens the way.
    fn introduction(&mut self, payload: &[u8], now: Millis) -> Option<()> {
        let mut reader = Reader::new(payload);
        let discriminator = reader.vlu_bytes()?;
        if discriminator.get(2..) != Some(&self.peer_id[..]) {
            return None;
        }
        let (kind, address) = read_address(&mut reader)?;
        let tag: [u8; 16] = reader.bytes(16)?.try_into().ok()?;
        tracing::debug!("the server introduces a peer at {address} (kind {kind})");
        self.answer_hello(address, &tag, now);
        Some(())
    }

    /// A hello from a peer looking for this end.
    fn hello(&mut self, from: SocketAddr, payload: &[u8], now: Millis) -> Option<()> {
        let mut reader = Reader::new(payload);
        let discriminator = reader.vlu_bytes()?;
        let tag: [u8; 16] = reader.bytes(16)?.try_into().ok()?;
        let wanted = options(discriminator).find(|&(kind, _)| kind == 0x0f)?.1;
        if wanted != self.peer_id {
            return None;
        }
        tracing::debug!("hello from a peer at {from}");
        self.answer_hello(from, &tag, now);
        Some(())
    }

    fn answer_hello(&mut self, to: SocketAddr, tag: &[u8; 16], now: Millis) {
        let Some(value) = self.random_bytes::<64>() else {
            return;
        };
        if self.cookies.len() >= MAX_COOKIES {
            self.cookies.pop_front();
        }
        self.cookies.push_back(Cookie {
            value,
            issued: now,
            answer: None,
        });
        let mut message = vec![];
        put_vlu_bytes(&mut message, tag);
        put_vlu_bytes(&mut message, &value);
        message.extend_from_slice(&self.certificate);
        self.send_startup(to, 0, 0x70, &message, now);
    }

    /// A peer's keying message, answering a cookie this end handed out.
    fn keying(&mut self, from: SocketAddr, payload: &[u8], now: Millis) -> Option<()> {
        let mut reader = Reader::new(payload);
        let far_id = reader.u32()?;
        let cookie = reader.vlu_bytes()?;
        let far_certificate = reader.vlu_bytes()?;
        let far_component = reader.vlu_bytes()?;

        let index = self
            .cookies
            .iter()
            .position(|known| known.value[..] == *cookie)?;
        if let Some((address, datagram)) = &self.cookies[index].answer {
            // The answer was lost, so send it again.
            self.out.push_back((*address, datagram.clone()));
            return Some(());
        }

        let far_key = options(far_certificate)
            .find(|&(kind, _)| kind == 0x1d)
            .and_then(|(_, value)| group_2_key(value))?;
        let peer_id = crypto::sha256(far_certificate);

        // Both ends may have started a handshake with each other at the same
        // time. The one whose certificate orders first carries on as the
        // initiator and ignores the other's keying message
        // (RFC 7425 section 4.3.6).
        let also_started_here = self
            .handshakes
            .iter()
            .any(|handshake| matches!(handshake.target, Target::Peer(id) if id == peer_id));
        if also_started_here && self.certificate.as_slice() <= far_certificate {
            return Some(());
        }

        // One session a peer: a second handshake from the same peer replaces
        // nothing, and loses to a session already open.
        if self
            .sessions
            .values()
            .any(|session| session.peer_id == Some(peer_id))
        {
            return Some(());
        }
        if self.sessions.len() >= MAX_SESSIONS {
            tracing::debug!("too many sessions, a peer at {from} is turned away");
            return None;
        }

        let secret = self.key.shared_secret(&far_key)?;

        // This end's keying component: no packet HMAC, no session sequence
        // numbers, 64 bytes of extra randomness.
        let mut component = vec![0x03, 0x1a, 0x00, 0x00, 0x02, 0x1e, 0x00, 0x41, 0x0e];
        component.extend_from_slice(&self.random_bytes::<64>()?);
        let (encrypt, decrypt) = crypto::session_keys(&secret, &component, far_component);

        let near_id = self.new_session_id()?;
        let mut message = vec![];
        put_u32(&mut message, near_id);
        put_vlu_bytes(&mut message, &component);
        message.push(b'X');
        let datagram = self.send_startup(from, far_id, 0x78, &message, now);
        self.cookies[index].answer = Some((from, datagram));

        let session = Session::new(
            SessionConfig {
                near_id,
                far_id,
                address: from,
                encrypt,
                decrypt,
                responder: true,
                peer_id: Some(peer_id),
                near_nonce: crypto::hmac_sha256(&secret, &component),
                far_nonce: crypto::hmac_sha256(&secret, far_component),
            },
            now,
        );
        self.sessions.insert(near_id, session);
        // The same peer may have been sought from this end at the same time.
        self.handshakes
            .retain(|handshake| !matches!(handshake.target, Target::Peer(id) if id == peer_id));
        self.events.push_back(Event::PeerOpened {
            session: near_id,
            peer_id,
            initiator: false,
        });
        self.group_peer_opened(near_id, peer_id, false, now);
        Some(())
    }

    /// Sends a command to the server: its name, a transaction number, and
    /// its arguments.
    pub fn command(&mut self, name: &str, transaction: f64, arguments: &[Value], now: Millis) {
        let (Some(server), Some(flow)) = (self.server, self.command_flow) else {
            return;
        };
        // An AMF0 command message, at time zero.
        let mut message = vec![0x14, 0, 0, 0, 0];
        amf0::write(&mut message, &Value::String(name.to_string()));
        amf0::write(&mut message, &Value::Number(transaction));
        for argument in arguments {
            amf0::write(&mut message, argument);
        }
        self.send(server, flow, &message, now);
    }

    fn send_connect(&mut self, now: Millis) {
        let Some(server) = self.server else {
            return;
        };
        self.command_flow = self.open_flow(server, CONNECTION_FLOW, None);
        let text = |value: &str| Value::String(value.to_string());
        let properties = vec![
            ("app".to_string(), text(&self.config.app)),
            ("flashVer".to_string(), text(&self.config.flash_version)),
            ("swfUrl".to_string(), text(&self.config.swf_url)),
            ("tcUrl".to_string(), text(&self.config.url)),
            ("fpad".to_string(), Value::Bool(false)),
            ("capabilities".to_string(), Value::Number(235.0)),
            ("audioCodecs".to_string(), Value::Number(3575.0)),
            ("videoCodecs".to_string(), Value::Number(252.0)),
            ("videoFunction".to_string(), Value::Number(1.0)),
            ("pageUrl".to_string(), text(&self.config.page_url)),
            ("objectEncoding".to_string(), Value::Number(3.0)),
        ];
        self.command("connect", 1.0, &[Value::Object(properties)], now);
    }

    /// A message on the server's command flow.
    fn server_command(&mut self, session: u32, message: FlowMessage, now: Millis) {
        if self.server_flow.is_none() {
            self.server_flow = Some(message.flow);
        }
        let data = &message.data;
        // A message is its type, four bytes of time, and its body. A command
        // in the newer encoding has one more byte before the same body.
        let body = match data.first() {
            Some(0x14) => data.get(5..),
            Some(0x11) => data.get(6..),
            _ => None,
        };
        let values = body.map(amf0::read_all).unwrap_or_default();
        let name = values.first().and_then(Value::as_str).unwrap_or_default();
        let transaction = values.get(1).and_then(Value::as_number);

        if transaction == Some(1.0) && (name == "_result" || name == "_error") && !self.connected {
            let info = values.get(3).cloned().unwrap_or(Value::Null);
            if name == "_result" {
                self.connected = true;
                // Tell the server where this end can be reached directly.
                let addresses: Vec<Value> = self
                    .config
                    .local_addresses
                    .iter()
                    .map(|address| Value::String(address.to_string()))
                    .collect();
                let mut arguments = vec![Value::Null];
                arguments.extend(addresses);
                self.command("setPeerInfo", 0.0, &arguments, now);
                self.events.push_back(Event::Connected { info });
            } else {
                self.events.push_back(Event::Rejected { info });
            }
            return;
        }
        self.events.push_back(Event::Message { session, message });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            url: "rtmfp://203.0.113.1/app".to_string(),
            app: "app".to_string(),
            swf_url: String::new(),
            page_url: String::new(),
            flash_version: "WIN 32,0,0,465".to_string(),
            local_addresses: vec![],
        }
    }

    fn counting() -> Random {
        let mut state = 7u8;
        Box::new(move |bytes: &mut [u8]| {
            for byte in bytes {
                state = state.wrapping_mul(31).wrapping_add(17);
                *byte = state;
            }
            Ok(())
        })
    }

    #[test]
    fn an_unanswered_connection_repeats_its_hello_then_fails_as_air_does() {
        let server: SocketAddr = "203.0.113.1:1935".parse().unwrap();
        let mut connection = Connection::new(config(), server, counting(), 0).unwrap();
        let mut hellos = vec![];
        let mut failed = None;
        let mut now = 0;
        while failed.is_none() && now <= 200_000 {
            connection.handle_timeout(now);
            while connection.poll_transmit().is_some() {
                hellos.push(now);
            }
            while let Some(event) = connection.poll_event() {
                if event == Event::Failed {
                    failed = Some(now);
                }
            }
            now = connection.next_timeout(now + 1);
        }
        // The times AIR 29 sends its hellos at, and gives up at, when nothing answers.
        assert_eq!(
            hellos,
            [
                0, 1_500, 4_500, 9_000, 15_000, 22_500, 31_500, 42_000, 54_000, 67_500, 82_500
            ]
        );
        assert_eq!(failed, Some(95_000));
    }

    #[test]
    fn a_failing_random_source_is_reported() {
        let failing: Random = Box::new(|_: &mut [u8]| Err(RandomError));
        let server = "203.0.113.1:1935".parse().unwrap();
        assert!(Connection::new(config(), server, failing, 0).is_err());
    }

    #[test]
    fn only_unicast_addresses_with_a_port_are_tried() {
        for usable in [
            "198.51.100.1:1",
            "127.0.0.1:1",
            "10.1.2.3:1",
            "192.168.1.1:1",
            "169.254.0.1:1",
            "[::1]:1",
            "[fe80::1]:1",
            "[fd00::1]:1",
        ] {
            assert!(is_unicast(usable.parse().unwrap()), "{usable}");
        }
        for never in [
            "0.0.0.0:1",
            "[::]:1",
            "224.0.0.1:1",
            "[ff02::1]:1",
            "255.255.255.255:1",
            "[::ffff:255.255.255.255]:1",
            "198.51.100.1:0",
        ] {
            assert!(!is_unicast(never.parse().unwrap()), "{never}");
        }
    }

    #[test]
    fn a_server_redirect_to_lan_and_loopback_addresses_is_followed() {
        let server: SocketAddr = "203.0.113.1:1935".parse().unwrap();
        let mut connection = Connection::new(config(), server, counting(), 0).unwrap();
        while connection.poll_transmit().is_some() {}
        let tag = connection.handshakes[0].tag;
        let mut redirect = vec![];
        put_vlu_bytes(&mut redirect, &tag);
        redirect.extend_from_slice(&[0x01, 192, 168, 1, 20, 0xc3, 0x50]);
        redirect.extend_from_slice(&[0x01, 127, 0, 0, 1, 0xc3, 0x51]);
        redirect.extend_from_slice(&[0x01, 224, 0, 0, 1, 0xc3, 0x52]);
        let lan: SocketAddr = "192.168.1.20:50000".parse().unwrap();
        let loopback: SocketAddr = "127.0.0.1:50001".parse().unwrap();

        // From anywhere but the server, nothing happens.
        let elsewhere: SocketAddr = "198.51.100.200:1935".parse().unwrap();
        assert!(connection.redirect(elsewhere, &redirect, 1).is_none());
        assert!(connection.poll_transmit().is_none());

        // From the server, hellos go to both, but not to the multicast one.
        assert!(connection.redirect(server, &redirect, 1).is_some());
        assert_eq!(connection.handshakes[0].addresses, [server, lan, loopback]);
        let sent: Vec<SocketAddr> = std::iter::from_fn(|| connection.poll_transmit())
            .map(|(to, _)| to)
            .collect();
        assert_eq!(sent, [lan, loopback]);
    }

    #[test]
    fn garbage_datagrams_are_dropped() {
        let server: SocketAddr = "203.0.113.1:1935".parse().unwrap();
        let mut connection = Connection::new(config(), server, counting(), 0).unwrap();
        while connection.poll_transmit().is_some() {}
        let mut state = 0x9e37_79b9u32;
        for round in 0..3000usize {
            let len = round % 120;
            let mut datagram: Vec<u8> = (0..len)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state as u8
                })
                .collect();
            if round % 2 == 0 && len >= 20 {
                // A well sealed startup packet of garbage chunks.
                let body = datagram.split_off(4);
                datagram = DEFAULT_PACKET_KEY.seal(0, &body);
            }
            connection.handle_datagram(server, &datagram, 1);
        }
        assert!(connection.sessions.is_empty());
    }

    #[test]
    fn cookies_are_capped() {
        let server: SocketAddr = "203.0.113.1:1935".parse().unwrap();
        let mut connection = Connection::new(config(), server, counting(), 0).unwrap();
        for port in 0..(MAX_COOKIES as u16 * 2) {
            let peer = SocketAddr::new(server.ip(), 2000 + port);
            connection.answer_hello(peer, &[0; 16], 1);
        }
        assert_eq!(connection.cookies.len(), MAX_COOKIES);
    }

    #[test]
    fn a_redirect_from_anyone_but_the_server_is_ignored() {
        let server: SocketAddr = "203.0.113.1:1935".parse().unwrap();
        let mut connection = Connection::new(config(), server, counting(), 0).unwrap();
        let tag = connection.handshakes[0].tag;
        let mut redirect = vec![];
        put_vlu_bytes(&mut redirect, &tag);
        for last in 0..(MAX_HANDSHAKE_ADDRESSES as u8 * 2) {
            redirect.extend_from_slice(&[0x02, 198, 51, 100, last, 0x07, 0x8f]);
        }
        let elsewhere: SocketAddr = "198.51.100.200:1935".parse().unwrap();
        assert!(connection.redirect(elsewhere, &redirect, 1).is_none());
        assert_eq!(connection.handshakes[0].addresses, [server]);
        assert!(connection.redirect(server, &redirect, 1).is_some());
        assert_eq!(
            connection.handshakes[0].addresses.len(),
            MAX_HANDSHAKE_ADDRESSES
        );
    }

    #[test]
    fn the_next_timeout_is_a_real_deadline() {
        let server: SocketAddr = "203.0.113.1:1935".parse().unwrap();
        let connection = Connection::new(config(), server, counting(), 0).unwrap();
        // The first hello went at once; the next is due after the interval.
        assert_eq!(connection.next_timeout(0), HELLO_INTERVAL);
        assert_eq!(
            connection.next_timeout(HELLO_INTERVAL + 5),
            HELLO_INTERVAL + 5
        );
    }
}
