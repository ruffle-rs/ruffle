//! Connections joining a group through a server, entirely in memory.
//!
//! The server here is a minimal one written for these tests: it accepts
//! connections, tells one member of a group about each new member, and
//! redirects a peer lookup to the address of that peer.

use ruffle_rtmfp::amf0::{self, Value};
use ruffle_rtmfp::connection::CONNECTION_FLOW;
use ruffle_rtmfp::crypto::{self, DEFAULT_KEY, DhKey};
use ruffle_rtmfp::session::{FlowMessage, Session, SessionConfig};
use ruffle_rtmfp::util::{Reader, put_chunk, put_u16, put_u32, put_vlu, put_vlu_bytes};
use ruffle_rtmfp::{Config, Connection, Event, GroupId, Millis, Random};
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;

const GROUP_FLOW: &[u8] = b"\x00GC";
const SPECIFIER: &str = "G:027f0201010103010c050e74657374011b00";

/// A deterministic source of bytes, different for each seed.
fn random(seed: u64) -> Random {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    Box::new(move |bytes: &mut [u8]| {
        for byte in bytes {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = (state >> 24) as u8;
        }
        Ok(())
    })
}

struct Member {
    session: u32,
    group: Vec<u8>,
    /// The flow the member joined the group on.
    flow: u64,
}

struct Server {
    address: SocketAddr,
    random: Random,
    sessions: HashMap<u32, Session>,
    /// The address of each connected peer.
    peers: HashMap<[u8; 32], SocketAddr>,
    members: Vec<Member>,
    out: VecDeque<(SocketAddr, Vec<u8>)>,
}

impl Server {
    fn new(address: SocketAddr) -> Self {
        Self {
            address,
            random: random(1),
            sessions: HashMap::new(),
            peers: HashMap::new(),
            members: vec![],
            out: VecDeque::new(),
        }
    }

    fn random_bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut bytes = [0; N];
        (self.random)(&mut bytes).unwrap();
        bytes
    }

    fn send_startup(&mut self, to: SocketAddr, session_id: u32, kind: u8, payload: &[u8]) {
        let mut packet = vec![0x0b];
        put_u16(&mut packet, 0);
        put_chunk(&mut packet, kind, payload);
        self.out
            .push_back((to, crypto::seal(&DEFAULT_KEY, session_id, &packet)));
    }

    fn handle_datagram(&mut self, from: SocketAddr, datagram: &[u8], now: Millis) {
        let session_id = crypto::session_id(datagram).unwrap();
        if let Some(session) = self.sessions.get_mut(&session_id) {
            let packet = session.open(datagram).unwrap();
            let received = session.receive(&packet, from, now).unwrap();
            for message in received.messages {
                self.message(session_id, message);
            }
            return;
        }

        let packet = crypto::open(&DEFAULT_KEY, datagram).unwrap();
        let mut reader = Reader::new(&packet);
        reader.bytes(3).unwrap();
        let kind = reader.u8().unwrap();
        let len = reader.u16().unwrap();
        let mut payload = Reader::new(reader.bytes(usize::from(len)).unwrap());
        match kind {
            0x30 => {
                let mut discriminator = Reader::new(payload.vlu_bytes().unwrap());
                let tag = payload.bytes(16).unwrap();
                let mut option = Reader::new(discriminator.vlu_bytes().unwrap());
                if option.vlu() == Some(0x0f) {
                    // A lookup of a peer: redirect it to the peer's address.
                    let peer_id: [u8; 32] = option.rest().try_into().unwrap();
                    if let Some(SocketAddr::V4(address)) = self.peers.get(&peer_id).copied() {
                        let mut redirect = vec![];
                        put_vlu_bytes(&mut redirect, tag);
                        redirect.push(0x02);
                        redirect.extend_from_slice(&address.ip().octets());
                        put_u16(&mut redirect, address.port());
                        self.send_startup(from, 0, 0x71, &redirect);
                    }
                } else {
                    // A hello for the server: answer with a cookie and a
                    // certificate that holds no key.
                    let cookie = self.random_bytes::<64>();
                    let mut answer = vec![];
                    put_vlu_bytes(&mut answer, tag);
                    put_vlu_bytes(&mut answer, &cookie);
                    answer.extend_from_slice(&[0x01, 0x0a]);
                    self.send_startup(from, 0, 0x70, &answer);
                }
            }
            0x38 => {
                let far_id = payload.u32().unwrap();
                let _cookie = payload.vlu_bytes().unwrap();
                let far_certificate = payload.vlu_bytes().unwrap();
                let far_component = payload.vlu_bytes().unwrap();
                // The certificate is one option: a group number and a key.
                let far_key = &far_certificate[far_certificate.len() - 128..];
                let peer_id = crypto::sha256(far_certificate);

                // The server's key only lasts for this session, so it is
                // sent in the keying component.
                let key = DhKey::new(&self.random_bytes::<128>());
                let mut component = vec![];
                put_vlu(&mut component, key.public.len() as u64 + 2);
                component.extend_from_slice(&[0x0d, 0x02]);
                component.extend_from_slice(&key.public);
                component.extend_from_slice(&[0x41, 0x0e]);
                component.extend_from_slice(&self.random_bytes::<64>());

                let secret = key.shared_secret(far_key).unwrap();
                let (encrypt, decrypt) = crypto::session_keys(&secret, &component, far_component);
                let near_id = u32::from_be_bytes(self.random_bytes()) | 1;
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
                self.peers.insert(peer_id, from);

                let mut answer = vec![];
                put_u32(&mut answer, near_id);
                put_vlu_bytes(&mut answer, &component);
                answer.push(b'X');
                self.send_startup(from, far_id, 0x78, &answer);
            }
            _ => panic!("unexpected startup chunk {kind:02x}"),
        }
    }

    fn message(&mut self, session_id: u32, message: FlowMessage) {
        if *message.signature == *CONNECTION_FLOW {
            let values = amf0::read_all(&message.data[5..]);
            if values[0].as_str() == Some("connect") {
                let info = Value::Object(vec![(
                    "code".to_string(),
                    Value::String("NetConnection.Connect.Success".to_string()),
                )]);
                let mut result = vec![0x14, 0, 0, 0, 0];
                amf0::write(&mut result, &Value::String("_result".to_string()));
                amf0::write(&mut result, &Value::Number(1.0));
                amf0::write(&mut result, &Value::Null);
                amf0::write(&mut result, &info);
                let session = self.sessions.get_mut(&session_id).unwrap();
                let flow = session.open_flow(CONNECTION_FLOW, Some(message.flow));
                session.send(flow, &result);
            }
        } else if *message.signature == *GROUP_FLOW {
            assert_eq!(message.data[..3], [0x01, 0x21, 0x15]);
            let group = message.data[3..].to_vec();
            let peer_id = self.sessions[&session_id].peer_id.unwrap();

            // Only one member is told about the new one. The others find it
            // through the reports of their neighbors.
            if let Some(member) = self.members.iter().find(|member| member.group == group) {
                let mut notice = vec![0x0b];
                notice.extend_from_slice(&peer_id);
                let session = self.sessions.get_mut(&member.session).unwrap();
                let flow = session.open_flow(GROUP_FLOW, Some(member.flow));
                session.send(flow, &notice);
            }
            self.members.push(Member {
                session: session_id,
                group,
                flow: message.flow,
            });
        }
    }

    fn handle_timeout(&mut self, now: Millis) {
        for session in self.sessions.values_mut() {
            session.transmit(now, &mut self.out);
        }
    }
}

/// A server and some connections, with the datagrams between them.
struct Network {
    now: Millis,
    server: Server,
    clients: Vec<(SocketAddr, Connection)>,
    events: Vec<Vec<Event>>,
    impairment: Option<Impairment>,
    /// Datagrams on their way: when they arrive, from, to, and the bytes.
    in_flight: Vec<(Millis, SocketAddr, SocketAddr, Vec<u8>)>,
}

/// What a bad network does to each datagram, decided by a seeded generator.
struct Impairment {
    /// Chances out of 100 that a datagram is lost, and that it arrives twice.
    lost: u64,
    duplicated: u64,
    /// The most a datagram is held back, so that later ones can overtake it.
    max_delay: Millis,
    state: u64,
}

impl Impairment {
    fn new(seed: u64, lost: u64, duplicated: u64, max_delay: Millis) -> Self {
        Self {
            lost,
            duplicated,
            max_delay,
            state: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
        }
    }

    fn next(&mut self, below: u64) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state % below
    }

    /// When each copy of a datagram sent at `now` arrives: none if it is lost.
    fn arrivals(&mut self, now: Millis) -> Vec<Millis> {
        if self.next(100) < self.lost {
            return vec![];
        }
        let copies = if self.next(100) < self.duplicated {
            2
        } else {
            1
        };
        (0..copies)
            .map(|_| now + self.next(self.max_delay + 1))
            .collect()
    }
}

impl Network {
    fn new() -> Self {
        Self {
            now: 0,
            server: Server::new("10.0.0.1:1935".parse().unwrap()),
            clients: vec![],
            events: vec![],
            impairment: None,
            in_flight: vec![],
        }
    }

    /// A network that loses, duplicates and reorders datagrams.
    fn impaired(impairment: Impairment) -> Self {
        Self {
            impairment: Some(impairment),
            ..Self::new()
        }
    }

    /// Adds a connection and returns its index.
    fn connect(&mut self) -> usize {
        let index = self.clients.len();
        let address: SocketAddr = format!("10.0.1.{}:50000", index + 1).parse().unwrap();
        let config = Config {
            url: "rtmfp://10.0.0.1/app".to_string(),
            app: "app".to_string(),
            swf_url: String::new(),
            page_url: String::new(),
            flash_version: "WIN 32,0,0,465".to_string(),
            local_addresses: vec![address],
        };
        let seed = index as u64 + 2;
        let connection =
            Connection::new(config, self.server.address, random(seed), self.now).unwrap();
        self.clients.push((address, connection));
        self.events.push(vec![]);
        index
    }

    /// Sends every queued datagram, delivers the ones due by now, then lets
    /// 10 ms pass.
    fn step(&mut self) {
        let mut sent: Vec<(SocketAddr, SocketAddr, Vec<u8>)> = vec![];
        while let Some((to, datagram)) = self.server.out.pop_front() {
            sent.push((self.server.address, to, datagram));
        }
        for (address, connection) in &mut self.clients {
            while let Some((to, datagram)) = connection.poll_transmit() {
                sent.push((*address, to, datagram));
            }
        }
        for (from, to, datagram) in sent {
            let arrivals = match &mut self.impairment {
                Some(impairment) => impairment.arrivals(self.now),
                None => vec![self.now],
            };
            for arrival in arrivals {
                self.in_flight.push((arrival, from, to, datagram.clone()));
            }
        }
        // Stable, so datagrams due at the same moment keep the order they were sent in.
        self.in_flight.sort_by_key(|(arrival, ..)| *arrival);
        let due = self
            .in_flight
            .partition_point(|(arrival, ..)| *arrival <= self.now);
        let datagrams: Vec<_> = self.in_flight.drain(..due).collect();
        for (_, from, to, datagram) in datagrams {
            if to == self.server.address {
                self.server.handle_datagram(from, &datagram, self.now);
            } else if let Some((_, connection)) =
                self.clients.iter_mut().find(|(address, _)| *address == to)
            {
                connection.handle_datagram(from, &datagram, self.now);
            }
        }

        self.now += 10;
        self.server.handle_timeout(self.now);
        for (index, (_, connection)) in self.clients.iter_mut().enumerate() {
            connection.handle_timeout(self.now);
            while let Some(event) = connection.poll_event() {
                self.events[index].push(event);
            }
        }
    }

    /// Steps until `done` holds, for up to 5 seconds.
    fn run_until(&mut self, done: impl Fn(&Self) -> bool) {
        self.run_within(5_000, done);
    }

    /// Steps until `done` holds, for up to `limit` milliseconds.
    fn run_within(&mut self, limit: Millis, done: impl Fn(&Self) -> bool) {
        for _ in 0..limit / 10 {
            if done(self) {
                return;
            }
            self.step();
        }
        panic!("the network did not get there: {:?}", self.events);
    }

    fn client(&mut self, index: usize) -> &mut Connection {
        &mut self.clients[index].1
    }

    fn peer_id(&self, index: usize) -> [u8; 32] {
        self.clients[index].1.peer_id()
    }

    fn join(&mut self, index: usize) -> GroupId {
        let now = self.now;
        self.client(index).join_group(SPECIFIER, now).unwrap()
    }

    /// Whether every connection has as many neighbors as there are others.
    fn all_neighbors(&self, group: GroupId) -> bool {
        self.clients
            .iter()
            .all(|(_, connection)| connection.neighbor_count(group) == self.clients.len() - 1)
    }
}

#[test]
fn a_connection_is_accepted() {
    let mut network = Network::new();
    let a = network.connect();
    network.run_until(|network| network.clients[a].1.is_connected());

    let Event::Connected { info } = &network.events[a][0] else {
        panic!("not connected: {:?}", network.events[a]);
    };
    let code = info.get("code").and_then(Value::as_str);
    assert_eq!(code, Some("NetConnection.Connect.Success"));
    assert!(network.clients[a].1.far_id().is_some());
}

#[test]
fn two_members_become_neighbors_and_exchange_messages() {
    let mut network = Network::new();
    let a = network.connect();
    let b = network.connect();
    network.run_until(|network| network.clients.iter().all(|(_, c)| c.is_connected()));

    let group = network.join(a);
    assert_eq!(network.join(b), group);
    network.run_until(|network| network.all_neighbors(group));

    let connected = |peer_id| Event::NeighborConnected { group, peer_id };
    assert!(network.events[a].contains(&connected(network.peer_id(b))));
    assert!(network.events[b].contains(&connected(network.peer_id(a))));

    let now = network.now;
    let hello = b"\x02\x00\x05hello";
    assert_eq!(
        network.client(a).send_to_all_neighbors(group, hello, now),
        1
    );
    let reply = b"\x02\x00\x05reply";
    assert_eq!(
        network.client(b).send_to_all_neighbors(group, reply, now),
        1
    );

    let message = |from, data: &[u8]| Event::GroupMessage {
        group,
        from,
        data: data.to_vec(),
    };
    let expected_at_b = message(network.peer_id(a), hello);
    let expected_at_a = message(network.peer_id(b), reply);
    network.run_until(|network| {
        network.events[b].contains(&expected_at_b) && network.events[a].contains(&expected_at_a)
    });
}

#[test]
fn members_the_server_did_not_introduce_meet_through_reports() {
    let mut network = Network::new();
    let a = network.connect();
    let b = network.connect();
    let c = network.connect();
    network.run_until(|network| network.clients.iter().all(|(_, c)| c.is_connected()));

    // The server only tells the first member about each of the others, so
    // the second and third have to learn of each other from its reports.
    let group = network.join(a);
    network.join(b);
    network.join(c);
    network.run_until(|network| network.all_neighbors(group));

    let now = network.now;
    let value = b"\x02\x00\x03all";
    assert_eq!(
        network.client(c).send_to_all_neighbors(group, value, now),
        2
    );
    let expected = Event::GroupMessage {
        group,
        from: network.peer_id(c),
        data: value.to_vec(),
    };
    network.run_until(|network| {
        network.events[a].contains(&expected) && network.events[b].contains(&expected)
    });
}

#[test]
fn a_member_that_leaves_is_no_longer_a_neighbor() {
    let mut network = Network::new();
    let a = network.connect();
    let b = network.connect();
    network.run_until(|network| network.clients.iter().all(|(_, c)| c.is_connected()));
    let group = network.join(a);
    network.join(b);
    network.run_until(|network| network.all_neighbors(group));

    let now = network.now;
    network.client(a).leave_group(group, now);
    let gone = Event::NeighborDisconnected {
        group,
        peer_id: network.peer_id(a),
    };
    network.run_until(|network| network.events[b].contains(&gone));
    assert_eq!(network.clients[b].1.neighbor_count(group), 0);
}

/// The messages `from` sent that `to` received, in the order it got them.
fn received(network: &Network, to: usize, from: [u8; 32]) -> Vec<Vec<u8>> {
    network.events[to]
        .iter()
        .filter_map(|event| match event {
            Event::GroupMessage {
                from: sender, data, ..
            } if *sender == from => Some(data.clone()),
            _ => None,
        })
        .collect()
}

/// `members` connections join a group on a network that loses a fifth of the
/// datagrams, duplicates some and reorders the rest, then each sends a stream
/// of messages to all its neighbors. Every member must get every other
/// member's messages exactly once, in the order they were sent.
fn group_survives_a_bad_network(seed: u64, members: usize) {
    const MESSAGES: usize = 100;
    let mut network = Network::impaired(Impairment::new(seed, 20, 5, 60));
    let clients: Vec<usize> = (0..members).map(|_| network.connect()).collect();
    network.run_within(120_000, |network| {
        network.clients.iter().all(|(_, c)| c.is_connected())
    });
    let group = network.join(clients[0]);
    for &client in &clients[1..] {
        network.join(client);
    }
    network.run_within(120_000, |network| network.all_neighbors(group));

    // An AMF string per message, numbered per sender.
    let message = |client: usize, n: usize| {
        let text = format!("{client}:{n:03}");
        let mut data = vec![0x02, 0x00, text.len() as u8];
        data.extend_from_slice(text.as_bytes());
        data
    };
    for n in 0..MESSAGES {
        let now = network.now;
        for &client in &clients {
            let data = message(client, n);
            assert_eq!(
                network
                    .client(client)
                    .send_to_all_neighbors(group, &data, now),
                members - 1
            );
        }
        network.step();
    }

    let complete = |network: &Network| {
        clients.iter().all(|&to| {
            clients
                .iter()
                .filter(|&&from| from != to)
                .all(|&from| received(network, to, network.peer_id(from)).len() >= MESSAGES)
        })
    };
    network.run_within(30_000, complete);
    for &to in &clients {
        for &from in clients.iter().filter(|&&from| from != to) {
            let expected: Vec<_> = (0..MESSAGES).map(|n| message(from, n)).collect();
            assert_eq!(
                received(&network, to, network.peer_id(from)),
                expected,
                "seed {seed}: what member {to} got from member {from}"
            );
        }
    }
}

#[test]
fn two_members_get_every_message_once_and_in_order_on_a_bad_network() {
    for seed in 0..20 {
        group_survives_a_bad_network(seed, 2);
    }
}

#[test]
fn three_members_get_every_message_once_and_in_order_on_a_bad_network() {
    for seed in 0..20 {
        group_survives_a_bad_network(seed, 3);
    }
}

#[test]
fn members_of_different_groups_do_not_become_neighbors() {
    let mut network = Network::new();
    let a = network.connect();
    let b = network.connect();
    network.run_until(|network| network.clients.iter().all(|(_, c)| c.is_connected()));

    let group = network.join(a);
    let now = network.now;
    let other = network
        .client(b)
        .join_group("G:027f0201010103010c050e6f74686572011b00", now)
        .unwrap();
    assert_ne!(group, other);
    for _ in 0..200 {
        network.step();
    }
    assert_eq!(network.clients[a].1.neighbor_count(group), 0);
    assert_eq!(network.clients[b].1.neighbor_count(other), 0);
}
