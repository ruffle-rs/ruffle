//! Groups: joining one on the server, becoming neighbors with the members
//! it introduces, and sending messages straight to those neighbors.
//!
//! No public document describes this part of what Flash Player does. What is
//! here was worked out against the player itself, and covers what a
//! `NetGroup` needs for `sendToAllNeighbors`: no posting, no object
//! replication, no multicast streams.

use crate::Millis;
use crate::connection::{Connection, Event, read_address};
use crate::crypto::{hmac_sha256, sha256};
use crate::session::FlowMessage;
use crate::util::{Reader, hex, put_u16};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use subtle::ConstantTimeEq;

/// The metadata of the flow that tells the server which group to join.
const SERVER_GROUP_FLOW: &[u8] = b"\x00GC";
/// The metadata of the flow two members of a group talk on.
const NEIGHBOR_FLOW: &[u8] = b"\x00GR\x1c";
/// The metadata of the flow that carries messages to one neighbor.
const DIRECT_FLOW: &[u8] = b"\x00GR\x1d";
/// How often a neighbor is told again where this end is.
const REPORT_INTERVAL: Millis = 10_000;
/// The most neighbors a group has; past it, more members are not taken on.
pub const MAX_NEIGHBORS: usize = 64;
/// The most members a group seeks out at once.
pub const MAX_WANTED: usize = 32;
/// The most members of one report looked at.
const MAX_REPORTED_MEMBERS: usize = 64;
/// The most addresses of one reported member tried.
const MAX_REPORTED_ADDRESSES: usize = 4;

/// A group's id: the hash of its specifier, taken twice.
pub type GroupId = [u8; 32];

struct Neighbor {
    peer_id: [u8; 32],
    /// The flow this end talks to the neighbor on, once it has greeted it.
    flow: Option<u64>,
    /// The flow the neighbor talks to this end on, once it has greeted us.
    their_flow: Option<u64>,
    /// The flow messages to this neighbor alone go out on.
    direct_flow: Option<u64>,
    /// Whether both greetings are done and the neighbor has been reported.
    connected: bool,
    last_report: Millis,
}

pub(crate) struct Group {
    /// The specifier without its closing marker: the secret that members
    /// prove to each other they know.
    text: String,
    id: GroupId,
    /// The id in hexadecimal, as greetings carry it.
    id_hex: String,
    /// The flow to the server that keeps this end in the group.
    server_flow: u64,
    /// Members the server has named that this end is reaching out to.
    wanted: Vec<[u8; 32]>,
    /// Neighbors, by the session with each.
    neighbors: BTreeMap<u32, Neighbor>,
}

impl Group {
    /// Starts seeking a member, unless it is already sought or known or
    /// too many are. Returns whether it is now sought.
    fn want(&mut self, peer_id: [u8; 32]) -> bool {
        let known = self.wanted.contains(&peer_id)
            || self
                .neighbors
                .values()
                .any(|neighbor| neighbor.peer_id == peer_id);
        if known {
            return false;
        }
        if self.wanted.len() >= MAX_WANTED {
            tracing::debug!("too many members sought, {} is not", hex(&peer_id));
            return false;
        }
        self.wanted.push(peer_id);
        true
    }
}

fn put_address(out: &mut Vec<u8>, kind: u8, address: SocketAddr) {
    match address {
        SocketAddr::V4(v4) => {
            out.push(kind);
            out.extend_from_slice(&v4.ip().octets());
        }
        SocketAddr::V6(v6) => {
            out.push(kind | 0x80);
            out.extend_from_slice(&v6.ip().octets());
        }
    }
    put_u16(out, address.port());
}

impl Connection {
    /// Joins the group a specifier names (the text `GroupSpecifier` makes,
    /// starting `G:`). Returns the group's id, or `None` when there is no
    /// connection to join through.
    pub fn join_group(&mut self, groupspec: &str, now: Millis) -> Option<GroupId> {
        let server = self.server_session()?;
        if !self.is_connected() {
            return None;
        }
        let text = groupspec
            .strip_suffix("00")
            .unwrap_or(groupspec)
            .to_string();
        let id = sha256(&sha256(text.as_bytes()));
        if self.groups.iter().any(|group| group.id == id) {
            return Some(id);
        }

        let server_flow = self.open_flow(server, SERVER_GROUP_FLOW, self.server_flow())?;
        let mut join = vec![0x01, 0x21, 0x15];
        join.extend_from_slice(&id);
        self.send(server, server_flow, &join, now);

        self.groups.push(Group {
            text,
            id,
            id_hex: hex(&id),
            server_flow,
            wanted: vec![],
            neighbors: BTreeMap::new(),
        });
        self.events.push_back(Event::GroupJoined { group: id });
        Some(id)
    }

    /// Leaves a group: its neighbors are told, and so is the server.
    pub fn leave_group(&mut self, id: GroupId, now: Millis) {
        let Some(index) = self.groups.iter().position(|group| group.id == id) else {
            return;
        };
        let group = self.groups.remove(index);
        for (session, neighbor) in group.neighbors {
            for flow in [neighbor.flow, neighbor.direct_flow].into_iter().flatten() {
                self.close_flow(session, flow, now);
            }
        }
        if let Some(server) = self.server_session() {
            self.close_flow(server, group.server_flow, now);
        }
    }

    /// How many neighbors a group has.
    pub fn neighbor_count(&self, id: GroupId) -> usize {
        self.groups
            .iter()
            .find(|group| group.id == id)
            .map_or(0, |group| {
                group
                    .neighbors
                    .values()
                    .filter(|neighbor| neighbor.connected)
                    .count()
            })
    }

    /// Sends one value to every neighbor in a group, returning how many
    /// there were. The value is AMF0; Flash Player sends the marker that
    /// switches to AMF3 and then the value in AMF3.
    pub fn send_to_all_neighbors(&mut self, id: GroupId, value: &[u8], now: Millis) -> usize {
        let Some(index) = self.groups.iter().position(|group| group.id == id) else {
            return 0;
        };
        let sessions: Vec<u32> = self.groups[index]
            .neighbors
            .iter()
            .filter(|(_, neighbor)| neighbor.connected)
            .map(|(&session, _)| session)
            .collect();
        for &session in &sessions {
            let neighbor = &self.groups[index].neighbors[&session];
            let flow = match neighbor.direct_flow {
                Some(flow) => flow,
                None => {
                    // The flow answers the one the neighbor greeted this
                    // end on. Flash Player ignores messages on a flow that
                    // answers its own message flow, or none.
                    let their_flow = neighbor.their_flow;
                    let Some(flow) = self.open_flow(session, DIRECT_FLOW, their_flow) else {
                        continue;
                    };
                    if let Some(neighbor) = self.groups[index].neighbors.get_mut(&session) {
                        neighbor.direct_flow = Some(flow);
                    }
                    flow
                }
            };
            self.send(session, flow, value, now);
        }
        sessions.len()
    }

    /// Sends this end's greeting to a peer: the group, a proof that this
    /// end knows the group's specifier, and who it takes the peer to be.
    fn greet(&mut self, index: usize, session: u32, answering: Option<u64>, now: Millis) {
        let Some((_, far_nonce)) = self.session_nonces(session) else {
            return;
        };
        let Some(flow) = self.open_flow(session, NEIGHBOR_FLOW, answering) else {
            return;
        };
        let group = &mut self.groups[index];
        let Some(neighbor) = group.neighbors.get_mut(&session) else {
            return;
        };
        neighbor.flow = Some(flow);

        let mut greeting = vec![0x01, 0x41, 0x00];
        greeting.extend_from_slice(group.id_hex.as_bytes());
        greeting.extend_from_slice(&[0x21, 0x01]);
        greeting.extend_from_slice(&hmac_sha256(group.text.as_bytes(), &far_nonce));
        greeting.extend_from_slice(&[0x23, 0x03, 0x21, 0x0f]);
        greeting.extend_from_slice(&neighbor.peer_id);
        self.send(session, flow, &greeting, now);
    }

    /// Tells a neighbor where it is seen from here and where this end can
    /// be found.
    fn report(&mut self, index: usize, session: u32, now: Millis) {
        let Some(far) = self.session_address(session) else {
            return;
        };
        let Some(neighbor) = self.groups[index].neighbors.get_mut(&session) else {
            return;
        };
        neighbor.last_report = now;
        let Some(flow) = neighbor.flow else {
            return;
        };

        let mut report = vec![0x0a];
        let mut seen = vec![0x0d];
        put_address(&mut seen, 0x02, far);
        report.push(seen.len() as u8);
        report.extend_from_slice(&seen);
        let mut mine = vec![0x0a];
        put_address(&mut mine, 0x03, self.server_address);
        for &address in &self.config.local_addresses {
            put_address(&mut mine, 0x01, address);
        }
        report.push(mine.len() as u8);
        report.extend_from_slice(&mine);
        report.push(0);

        // Then the other neighbors: who each is, how long since it was
        // heard from, and where it can be found. This is how members that the
        // server never introduced to each other connect.
        let others: Vec<([u8; 32], Option<SocketAddr>)> = self.groups[index]
            .neighbors
            .iter()
            .filter(|&(&other, neighbor)| other != session && neighbor.connected)
            .map(|(&other, neighbor)| (neighbor.peer_id, self.session_address(other)))
            .collect();
        for (peer_id, address) in others {
            report.extend_from_slice(&[0x22, 0x21, 0x0f]);
            report.extend_from_slice(&peer_id);
            report.push(0);
            let mut found = vec![0x0a];
            if let Some(address) = address {
                put_address(&mut found, 0x02, address);
            }
            put_address(&mut found, 0x03, self.server_address);
            report.push(found.len() as u8);
            report.extend_from_slice(&found);
            report.push(0);
        }
        self.send(session, flow, &report, now);
    }

    /// A neighbor's report: after what it says about the two ends, the
    /// other members it knows. Any that are new are sought out.
    fn read_report(&mut self, session: u32, data: &[u8], now: Millis) -> Option<()> {
        let index = self
            .groups
            .iter()
            .position(|group| group.neighbors.contains_key(&session))?;
        let mut reader = Reader::new(data);
        reader.u8()?;
        // Blocks about the two ends of this session, up to an empty one.
        while !reader.vlu_bytes()?.is_empty() {}

        let mut members = 0;
        while reader.peek_u8() == Some(0x22) && members < MAX_REPORTED_MEMBERS {
            members += 1;
            let tagged = reader.vlu_bytes()?;
            let peer_id: [u8; 32] = tagged.get(2..)?.try_into().ok()?;
            let _seconds_since_heard = reader.vlu()?;
            let mut addresses = vec![];
            let mut block = Reader::new(reader.vlu_bytes()?);
            if block.u8() == Some(0x0a) {
                while let Some((kind, address)) = read_address(&mut block) {
                    // Where the member is, not the server it is known through.
                    if (kind == 0x01 || kind == 0x02)
                        && addresses.len() < MAX_REPORTED_ADDRESSES
                        && !addresses.contains(&address)
                    {
                        addresses.push(address);
                    }
                }
            }
            reader.u8()?;

            let own = self.peer_id();
            if peer_id != own
                && self.groups[index].neighbors.len() < MAX_NEIGHBORS
                && self.groups[index].want(peer_id)
            {
                self.connect_peer(peer_id, &addresses, now);
            }
        }
        Some(())
    }

    /// Looks at a message for anything to do with groups. Returns the
    /// message when it is not.
    pub(crate) fn group_message(
        &mut self,
        session: u32,
        message: FlowMessage,
        now: Millis,
    ) -> Option<FlowMessage> {
        let data = &message.data;

        if self.server_session() == Some(session) {
            // The server naming another member of a group this end is in.
            if *message.signature == *SERVER_GROUP_FLOW && data.first() == Some(&0x0b) {
                let peer_id = data
                    .get(1..33)
                    .and_then(|id| <[u8; 32]>::try_from(id).ok())?;
                // The flow answers the one this end joined the group on.
                let index = self
                    .groups
                    .iter()
                    .position(|group| Some(group.server_flow) == message.association)
                    .or(if self.groups.len() == 1 {
                        Some(0)
                    } else {
                        None
                    });
                if let Some(index) = index
                    && peer_id != self.peer_id()
                    && self.groups[index].want(peer_id)
                {
                    self.connect_peer(peer_id, &[], now);
                }
                return None;
            }
            return Some(message);
        }

        if *message.signature == *NEIGHBOR_FLOW {
            match data.first() {
                Some(0x01) => {
                    self.greeting(session, &message, now);
                }
                Some(0x0a) => {
                    self.read_report(session, data, now);
                }
                // The marks around the first report carry nothing.
                _ => {}
            }
            return None;
        }

        if *message.signature == *DIRECT_FLOW {
            let found = self.groups.iter().find_map(|group| {
                let neighbor = group.neighbors.get(&session)?;
                (neighbor.connected
                    && (message.association.is_none() || message.association == neighbor.flow))
                    .then_some((group.id, neighbor.peer_id))
            });
            if let Some((group, from)) = found {
                self.events.push_back(Event::GroupMessage {
                    group,
                    from,
                    data: message.data,
                });
            }
            return None;
        }

        Some(message)
    }

    /// A peer's greeting. If its proof holds, the peer is a neighbor.
    fn greeting(&mut self, session: u32, message: &FlowMessage, now: Millis) -> Option<()> {
        let data = &message.data;
        // The group's id in hexadecimal, the proof, and this end's peer id.
        if data.get(1..3)? != [0x41, 0x00] || data.get(67..69)? != [0x21, 0x01] {
            return None;
        }
        let named = data.get(3..67)?;
        let proof = data.get(69..101)?;
        let index = self
            .groups
            .iter()
            .position(|group| group.id_hex.as_bytes() == named)?;
        let (near_nonce, _) = self.session_nonces(session)?;
        let expected = hmac_sha256(self.groups[index].text.as_bytes(), &near_nonce);
        if !bool::from(proof.ct_eq(&expected)) {
            tracing::debug!("session {session:08x}: a greeting with a wrong proof");
            return None;
        }
        let peer_id = self.session_peer(session)?;
        let group = &self.groups[index];
        if !group.neighbors.contains_key(&session) && group.neighbors.len() >= MAX_NEIGHBORS {
            tracing::debug!("session {session:08x}: too many neighbors, greeting ignored");
            return None;
        }

        let neighbor = self.groups[index]
            .neighbors
            .entry(session)
            .or_insert(Neighbor {
                peer_id,
                flow: None,
                their_flow: None,
                direct_flow: None,
                connected: false,
                last_report: now,
            });
        neighbor.their_flow = Some(message.flow);
        if neighbor.connected {
            return Some(());
        }
        if neighbor.flow.is_none() {
            self.greet(index, session, Some(message.flow), now);
        }

        let neighbor = self.groups[index].neighbors.get_mut(&session)?;
        let flow = neighbor.flow?;
        neighbor.connected = true;
        self.send(session, flow, &[0x0e], now);
        let everyone: Vec<u32> = self.groups[index]
            .neighbors
            .iter()
            .filter(|(_, neighbor)| neighbor.connected)
            .map(|(&neighbor, _)| neighbor)
            .collect();
        for neighbor in everyone {
            self.report(index, neighbor, now);
        }
        self.events.push_back(Event::NeighborConnected {
            group: self.groups[index].id,
            peer_id,
        });
        Some(())
    }

    /// A session with a peer opened. If this end started it to reach a
    /// member of a group, it greets first.
    pub(crate) fn group_peer_opened(
        &mut self,
        session: u32,
        peer_id: [u8; 32],
        initiator: bool,
        now: Millis,
    ) {
        if !initiator {
            return;
        }
        let Some(index) = self
            .groups
            .iter()
            .position(|group| group.wanted.contains(&peer_id))
        else {
            return;
        };
        let group = &mut self.groups[index];
        group.wanted.retain(|wanted| *wanted != peer_id);
        if group.neighbors.len() >= MAX_NEIGHBORS {
            return;
        }
        group.neighbors.insert(
            session,
            Neighbor {
                peer_id,
                flow: None,
                their_flow: None,
                direct_flow: None,
                connected: false,
                last_report: now,
            },
        );
        self.greet(index, session, None, now);
    }

    /// A session ended, or a peer closed the flow it talked to this end on.
    pub(crate) fn group_neighbor_gone(&mut self, session: u32, flow: Option<u64>) {
        for group in &mut self.groups {
            let gone = group
                .neighbors
                .get(&session)
                .is_some_and(|neighbor| flow.is_none() || neighbor.their_flow == flow);
            if !gone {
                continue;
            }
            if let Some(neighbor) = group.neighbors.remove(&session)
                && neighbor.connected
            {
                self.events.push_back(Event::NeighborDisconnected {
                    group: group.id,
                    peer_id: neighbor.peer_id,
                });
            }
        }
    }

    /// A member being sought could not be reached.
    pub(crate) fn group_peer_failed(&mut self, peer_id: [u8; 32]) {
        for group in &mut self.groups {
            group.wanted.retain(|wanted| *wanted != peer_id);
        }
    }

    /// When a neighbor is next due a report.
    pub(crate) fn group_deadline(&self) -> Option<Millis> {
        self.groups
            .iter()
            .flat_map(|group| group.neighbors.values())
            .filter(|neighbor| neighbor.connected)
            .map(|neighbor| neighbor.last_report.saturating_add(REPORT_INTERVAL))
            .min()
    }

    pub(crate) fn group_timer(&mut self, now: Millis) {
        let mut due = vec![];
        for (index, group) in self.groups.iter().enumerate() {
            for (&session, neighbor) in &group.neighbors {
                if neighbor.connected && now.saturating_sub(neighbor.last_report) >= REPORT_INTERVAL
                {
                    due.push((index, session));
                }
            }
        }
        for (index, session) in due {
            self.report(index, session, now);
        }
    }
}
