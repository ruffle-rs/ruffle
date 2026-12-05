//! An open session: its keys, its flows in both directions, and the chunks
//! that carry them (RFC 7016 sections 2.3.11 to 2.3.16 and 3.6).

use crate::Millis;
use crate::crypto::PacketKey;
use crate::util::{Reader, hex, put_chunk, put_u16, put_vlu, put_vlu_bytes, vlu_len};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;
use std::sync::Arc;

/// The largest plain packet this end sends.
const MAX_PACKET: usize = 1180;
/// The most user data put in one fragment.
const MAX_FRAGMENT: usize = 1024;
/// How long a fragment waits for an acknowledgement before it is sent again.
const RESEND_AFTER: Millis = 500;
/// A fragment an acknowledgement reports lost is sent again at once only if
/// it went out at least this long ago, and at least a round trip ago.
const MIN_RESEND_INTERVAL: Millis = 10;
/// A fragment sent this many times without an answer ends the session.
const MAX_TRIES: u32 = 12;
/// A quiet session sends a ping this often.
const KEEPALIVE: Millis = 5_000;
/// A session that receives nothing for this long is considered dead.
const SILENCE_LIMIT: Millis = 95_000;

/// The most fragments past a gap a receiving flow keeps.
pub const MAX_WAITING_FRAGMENTS: usize = 256;
/// The largest message a receiving flow puts together.
pub const MAX_MESSAGE_SIZE: usize = 1 << 20;
/// The most receiving flows the far end may have open at once.
pub const MAX_RECEIVE_FLOWS: usize = 64;
/// The most ranges of one acknowledgement looked at.
const MAX_ACK_RANGES: usize = 256;
/// How many bytes of a chunk a trace line shows.
const TRACE_BYTES: usize = 40;

const FLAG_OPTIONS: u8 = 0x80;
const FLAG_BEFORE: u8 = 0x20;
const FLAG_AFTER: u8 = 0x10;
const FLAG_ABANDON: u8 = 0x02;
const FLAG_FINAL: u8 = 0x01;

struct Fragment {
    sequence: u64,
    flags: u8,
    data: Vec<u8>,
    sent_at: Option<Millis>,
    tries: u32,
}

struct SendFlow {
    /// The flow's metadata option, type byte first.
    signature: Vec<u8>,
    /// The receiving flow of the far end this one answers.
    association: Option<u64>,
    next_sequence: u64,
    /// Fragments not acknowledged yet, in order.
    unacked: VecDeque<Fragment>,
    /// Whether the far end has acknowledged anything on this flow, after
    /// which the options need not be repeated.
    acknowledged: bool,
    closed: bool,
}

struct ReceiveFlow {
    signature: Arc<[u8]>,
    association: Option<u64>,
    /// Every sequence number up to this one has been received or given up on.
    cumulative: u64,
    /// Fragments past a gap, waiting for it to fill.
    waiting: BTreeMap<u64, (u8, Vec<u8>)>,
    /// The fragments of a message still arriving.
    partial: Option<Vec<u8>>,
    acknowledgement_due: bool,
    finished: bool,
}

/// A whole message taken off a receiving flow.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowMessage {
    pub flow: u64,
    pub signature: Arc<[u8]>,
    pub association: Option<u64>,
    pub data: Vec<u8>,
}

/// The result of processing a received packet.
#[derive(Default)]
pub struct Received {
    pub messages: Vec<FlowMessage>,
    /// Payloads of forwarded hello chunks: a peer the server is introducing.
    pub introductions: Vec<Vec<u8>>,
    /// Receiving flows the far end has finished.
    pub finished_flows: Vec<u64>,
    /// Sending flows the far end has refused.
    pub refused_flows: Vec<u64>,
    pub closed: bool,
}

/// What a session is made from once its handshake is done.
pub struct SessionConfig {
    /// The id this end gave the session.
    pub near_id: u32,
    /// The id the far end gave it.
    pub far_id: u32,
    pub address: SocketAddr,
    pub encrypt: [u8; 16],
    pub decrypt: [u8; 16],
    /// Whether this end answered the handshake rather than started it.
    pub responder: bool,
    /// The far end's peer id, when it is a peer and not the server.
    pub peer_id: Option<[u8; 32]>,
    /// This end's secret nonce (RFC 7425 section 4.6.5).
    pub near_nonce: [u8; 32],
    /// The far end's secret nonce.
    pub far_nonce: [u8; 32],
}

/// A possible move of the far end to a new address.
struct Move {
    address: SocketAddr,
    /// What the ping sent there carries. Only the far end can answer it, as
    /// only it has the session's keys.
    nonce: [u8; 8],
    /// When the ping went, or `None` while it waits to be sent.
    sent_at: Option<Millis>,
}

pub struct Session {
    pub near_id: u32,
    pub far_id: u32,
    pub address: SocketAddr,
    encrypt: PacketKey,
    decrypt: PacketKey,
    /// Whether this end answered the handshake rather than started it.
    pub responder: bool,
    /// The far end's peer id, when it is a peer and not the server.
    pub peer_id: Option<[u8; 32]>,
    /// The session's two secret nonces, this end's and the far end's
    /// (RFC 7425 section 4.6.5).
    pub near_nonce: [u8; 32],
    pub far_nonce: [u8; 32],
    /// The last timestamp the far end sent, and when it came.
    far_time: Option<(u16, Millis)>,
    send_flows: BTreeMap<u64, SendFlow>,
    receive_flows: BTreeMap<u64, ReceiveFlow>,
    next_flow: u64,
    /// Complete chunks waiting for the next packet (e.g. ping replies).
    loose_chunks: Vec<Vec<u8>>,
    /// A smoothed round trip time, once one has been measured.
    round_trip: Option<Millis>,
    /// A new address the far end seems to have moved to, waiting for the
    /// answer to a ping sent there (RFC 7016 section 3.5.4.2).
    moving: Option<Move>,
    /// The nonce of the next such ping.
    next_nonce: u64,
    last_heard: Millis,
    last_sent: Millis,
    pub closed: bool,
}

/// A chunk's type and payload.
type Chunk<'a> = (u8, &'a [u8]);

/// Splits a packet into its timestamp, if it has one, and its chunks.
/// `None` if it is cut short anywhere.
fn split_packet(packet: &[u8]) -> Option<(Option<u16>, Vec<Chunk<'_>>)> {
    let mut reader = Reader::new(packet);
    let flags = reader.u8()?;
    let time = if flags & 0x08 != 0 {
        Some(reader.u16()?)
    } else {
        None
    };
    if flags & 0x04 != 0 {
        reader.u16()?;
    }
    let mut chunks = vec![];
    while let Some(kind) = reader.u8() {
        // Padding.
        if kind == 0xff || kind == 0x00 {
            break;
        }
        let len = usize::from(reader.u16()?);
        chunks.push((kind, reader.bytes(len)?));
    }
    Some((time, chunks))
}

/// The sequence ranges an acknowledgement says have arrived past its
/// cumulative one, in order. `None` if it is malformed or out of range.
fn acknowledged_ranges(
    kind: u8,
    cumulative: u64,
    chunk: &mut Reader<'_>,
) -> Option<Vec<(u64, u64)>> {
    let mut ranges: Vec<(u64, u64)> = vec![];
    let mut position = cumulative.checked_add(1)?;
    if kind == 0x51 {
        while !chunk.is_empty() && ranges.len() < MAX_ACK_RANGES {
            let holes = chunk.vlu()?.checked_add(1)?;
            let run = chunk.vlu()?.checked_add(1)?;
            let first = position.checked_add(holes)?;
            let last = first.checked_add(run - 1)?;
            ranges.push((first, last));
            position = last.checked_add(1)?;
        }
    } else {
        // A bitmap: the sequence number after the cumulative one is missing
        // by definition, then a bit each.
        position = position.checked_add(1)?;
        'bits: while let Some(bits) = chunk.u8() {
            for bit in 0..8 {
                if bits & (1 << bit) != 0 {
                    // Runs of bits become one range each.
                    if let Some(range) = ranges.last_mut()
                        && range.1.checked_add(1) == Some(position)
                    {
                        range.1 = position;
                    } else if ranges.len() >= MAX_ACK_RANGES {
                        break 'bits;
                    } else {
                        ranges.push((position, position));
                    }
                }
                position = position.checked_add(1)?;
            }
        }
    }
    Some(ranges)
}

impl Session {
    pub fn new(config: SessionConfig, now: Millis) -> Self {
        Self {
            near_id: config.near_id,
            far_id: config.far_id,
            address: config.address,
            encrypt: PacketKey::new(&config.encrypt),
            decrypt: PacketKey::new(&config.decrypt),
            responder: config.responder,
            peer_id: config.peer_id,
            near_nonce: config.near_nonce,
            far_nonce: config.far_nonce,
            far_time: None,
            send_flows: BTreeMap::new(),
            receive_flows: BTreeMap::new(),
            next_flow: 2,
            loose_chunks: vec![],
            round_trip: None,
            moving: None,
            next_nonce: 1,
            last_heard: now,
            last_sent: now,
            closed: false,
        }
    }

    /// Opens a sending flow and returns its id.
    pub fn open_flow(&mut self, signature: &[u8], association: Option<u64>) -> u64 {
        let id = self.next_flow;
        self.next_flow += 1;
        self.send_flows.insert(
            id,
            SendFlow {
                signature: signature.to_vec(),
                association,
                next_sequence: 1,
                unacked: VecDeque::new(),
                acknowledged: false,
                closed: false,
            },
        );
        id
    }

    /// Queues a message on a sending flow.
    pub fn send(&mut self, flow: u64, message: &[u8]) {
        let Some(flow) = self.send_flows.get_mut(&flow) else {
            return;
        };
        if flow.closed {
            return;
        }
        let pieces: Vec<&[u8]> = if message.is_empty() {
            vec![message]
        } else {
            message.chunks(MAX_FRAGMENT).collect()
        };
        let last = pieces.len() - 1;
        for (index, piece) in pieces.into_iter().enumerate() {
            let mut flags = 0;
            if index > 0 {
                flags |= FLAG_BEFORE;
            }
            if index < last {
                flags |= FLAG_AFTER;
            }
            flow.unacked.push_back(Fragment {
                sequence: flow.next_sequence,
                flags,
                data: piece.to_vec(),
                sent_at: None,
                tries: 0,
            });
            flow.next_sequence += 1;
        }
    }

    /// Ends a sending flow: nothing more will be sent on it.
    pub fn close_flow(&mut self, flow: u64) {
        let Some(flow) = self.send_flows.get_mut(&flow) else {
            return;
        };
        if flow.closed {
            return;
        }
        flow.closed = true;
        flow.unacked.push_back(Fragment {
            sequence: flow.next_sequence,
            flags: FLAG_FINAL | FLAG_ABANDON,
            data: vec![],
            sent_at: None,
            tries: 0,
        });
        flow.next_sequence += 1;
    }

    /// Asks the far end to close the session.
    pub fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            let mut chunk = vec![];
            put_chunk(&mut chunk, 0x0c, &[]);
            self.loose_chunks.push(chunk);
        }
    }

    /// Decrypts a datagram addressed to this session.
    pub fn open(&self, datagram: &[u8]) -> Option<Vec<u8>> {
        self.decrypt.open(datagram)
    }

    /// Decrypts a datagram addressed to this session into `buffer`, and
    /// returns the plain packet within it.
    pub fn open_into<'a>(&self, datagram: &[u8], buffer: &'a mut Vec<u8>) -> Option<&'a [u8]> {
        self.decrypt.open_into(datagram, buffer)
    }

    /// Takes in a decrypted packet. `None` if the packet is cut short; a
    /// chunk that makes no sense is dropped on its own.
    pub fn receive(&mut self, packet: &[u8], from: SocketAddr, now: Millis) -> Option<Received> {
        let Some((time, chunks)) = split_packet(packet) else {
            tracing::debug!(
                "session {:08x}: a packet from {from} is cut short, dropped",
                self.near_id
            );
            return None;
        };
        if let Some(time) = time {
            self.far_time = Some((time, now));
        }
        self.last_heard = now;

        let mut received = Received::default();
        // The flow, sequence number and offset of the last user data chunk,
        // which a "next user data" chunk counts on from.
        let mut previous: Option<(u64, u64, u64)> = None;
        let mut intact = true;
        let mut closing = false;
        let mut verified = false;
        for (kind, payload) in chunks {
            closing |= matches!(kind, 0x0c | 0x4c);
            if kind == 0x41
                && let Some(moving) = &self.moving
                && moving.address == from
                && payload == moving.nonce
            {
                verified = true;
            }
            tracing::trace!(
                "session {:08x} <- {kind:02x} [{}] {}",
                self.near_id,
                payload.len(),
                hex(&payload[..payload.len().min(TRACE_BYTES)])
            );
            if self
                .chunk(kind, payload, now, &mut previous, &mut received)
                .is_none()
            {
                tracing::debug!(
                    "session {:08x}: chunk {kind:02x} from {from} is malformed, dropped",
                    self.near_id
                );
                intact = false;
            }
        }

        // The far end may move (a rebound NAT mapping). A packet from a new
        // address could be a replay, so the move is only followed once a ping
        // sent there is answered, and never for a packet that is malformed or
        // closes the session.
        if self.address == from {
            self.moving = None;
        } else if intact && !closing {
            if verified {
                tracing::debug!(
                    "session {:08x} moves from {} to {from}",
                    self.near_id,
                    self.address
                );
                self.address = from;
                self.moving = None;
            } else if self.moving.as_ref().is_none_or(|moving| {
                // One ping at a time, so that packets replayed from yet
                // other addresses cannot keep putting off the real move.
                moving
                    .sent_at
                    .is_some_and(|sent_at| now.saturating_sub(sent_at) >= RESEND_AFTER)
            }) {
                let nonce = self.next_nonce.to_be_bytes();
                self.next_nonce += 1;
                self.moving = Some(Move {
                    address: from,
                    nonce,
                    sent_at: None,
                });
            }
        }
        Some(received)
    }

    /// Handles one chunk. `None` if it is malformed, before it changes
    /// anything.
    fn chunk(
        &mut self,
        kind: u8,
        payload: &[u8],
        now: Millis,
        previous: &mut Option<(u64, u64, u64)>,
        received: &mut Received,
    ) -> Option<()> {
        let mut chunk = Reader::new(payload);
        match kind {
            0x10 | 0x11 => {
                let flags = chunk.u8()?;
                let mut signature = None;
                let mut association = None;
                let (flow_id, sequence, offset) = if kind == 0x10 {
                    let flow_id = chunk.vlu()?;
                    let sequence = chunk.vlu()?;
                    let offset = chunk.vlu()?;
                    if flags & FLAG_OPTIONS != 0 {
                        loop {
                            let option = chunk.vlu_bytes()?;
                            let Some(&option_type) = option.first() else {
                                break;
                            };
                            match option_type {
                                0x00 => signature = Some(option),
                                0x0a => association = Reader::new(&option[1..]).vlu(),
                                _ => {}
                            }
                        }
                    }
                    (flow_id, sequence, offset)
                } else {
                    let (flow_id, sequence, offset) = (*previous)?;
                    (flow_id, sequence.checked_add(1)?, offset.checked_add(1)?)
                };
                *previous = Some((flow_id, sequence, offset));

                let flows = self.receive_flows.len();
                let flow = match self.receive_flows.entry(flow_id) {
                    Entry::Occupied(flow) => flow.into_mut(),
                    Entry::Vacant(vacant) => {
                        // A flow opens with its metadata; without it this
                        // is the tail of one already closed.
                        let Some(signature) = signature else {
                            return Some(());
                        };
                        if flows >= MAX_RECEIVE_FLOWS {
                            tracing::debug!(
                                "session {:08x}: too many flows, flow {flow_id} refused",
                                self.near_id
                            );
                            return Some(());
                        }
                        vacant.insert(ReceiveFlow {
                            signature: signature.into(),
                            association,
                            cumulative: 0,
                            waiting: BTreeMap::new(),
                            partial: None,
                            acknowledgement_due: false,
                            finished: false,
                        })
                    }
                };
                flow.acknowledgement_due = true;
                let was_finished = flow.finished;
                for data in flow.take_in(sequence, offset, flags, chunk.rest()) {
                    received.messages.push(FlowMessage {
                        flow: flow_id,
                        signature: Arc::clone(&flow.signature),
                        association: flow.association,
                        data,
                    });
                }
                if flow.finished && !was_finished {
                    received.finished_flows.push(flow_id);
                }
            }
            0x50 | 0x51 => {
                let flow_id = chunk.vlu()?;
                let _buffer_available = chunk.vlu()?;
                let cumulative = chunk.vlu()?;
                let ranges = acknowledged_ranges(kind, cumulative, &mut chunk)?;
                if let Some(flow) = self.send_flows.get_mut(&flow_id) {
                    flow.acknowledged = true;
                    let is_acknowledged = |sequence: u64| {
                        sequence <= cumulative
                            || ranges
                                .iter()
                                .any(|&(first, last)| (first..=last).contains(&sequence))
                    };

                    // Fragments sent once and acknowledged now measure the
                    // round trip (not resent ones: which copy arrived is unknown).
                    for fragment in &flow.unacked {
                        if fragment.tries == 1
                            && let Some(sent_at) = fragment.sent_at
                            && is_acknowledged(fragment.sequence)
                        {
                            let sample = now.saturating_sub(sent_at);
                            self.round_trip = Some(match self.round_trip {
                                None => sample,
                                Some(smoothed) => (smoothed * 7 + sample) / 8,
                            });
                            break;
                        }
                    }
                    let resend_after = self.round_trip.unwrap_or(0).max(MIN_RESEND_INTERVAL);

                    let highest = ranges.last().map(|range| range.1);
                    flow.unacked.retain_mut(|fragment| {
                        if is_acknowledged(fragment.sequence) {
                            return false;
                        }
                        // Something sent after it arrived: it was lost. It goes
                        // again at once, unless it went again so recently that
                        // this acknowledgement could not have seen it yet.
                        if highest.is_some_and(|highest| fragment.sequence < highest)
                            && fragment
                                .sent_at
                                .is_some_and(|sent_at| now.saturating_sub(sent_at) >= resend_after)
                        {
                            fragment.sent_at = None;
                        }
                        true
                    });
                    if flow.closed && flow.unacked.is_empty() {
                        self.send_flows.remove(&flow_id);
                    }
                }
            }
            0x18 => {
                // A buffer probe: the far end wants an acknowledgement.
                let flow_id = chunk.vlu()?;
                if let Some(flow) = self.receive_flows.get_mut(&flow_id) {
                    flow.acknowledgement_due = true;
                }
            }
            0x5e => {
                let flow_id = chunk.vlu()?;
                if self.send_flows.remove(&flow_id).is_some() {
                    received.refused_flows.push(flow_id);
                }
            }
            0x01 => {
                let mut answer = vec![];
                put_chunk(&mut answer, 0x41, payload);
                self.loose_chunks.push(answer);
            }
            0x41 => {}
            0x0c => {
                let mut answer = vec![];
                put_chunk(&mut answer, 0x4c, &[]);
                self.loose_chunks.push(answer);
                self.closed = true;
                received.closed = true;
            }
            0x4c => {
                self.closed = true;
                received.closed = true;
            }
            0x0f => received.introductions.push(payload.to_vec()),
            other => {
                tracing::debug!(
                    "session {:08x}: chunk {other:02x} not handled: {}",
                    self.near_id,
                    hex(payload)
                );
            }
        }
        Some(())
    }

    /// Whether the session should be dropped: closed with nothing
    /// left to say, silent for too long, or unanswered.
    pub fn is_dead(&self, now: Millis) -> bool {
        now.saturating_sub(self.last_heard) > SILENCE_LIMIT
            || self
                .send_flows
                .values()
                .flat_map(|flow| flow.unacked.iter())
                .any(|fragment| fragment.tries > MAX_TRIES)
    }

    /// Whether anything is waiting on a timer.
    pub fn has_work(&self) -> bool {
        !self.loose_chunks.is_empty()
            || self
                .send_flows
                .values()
                .any(|flow| !flow.unacked.is_empty())
            || self
                .receive_flows
                .values()
                .any(|flow| flow.acknowledgement_due)
            || self
                .moving
                .as_ref()
                .is_some_and(|moving| moving.sent_at.is_none())
    }

    /// How long a fragment sent `tries` times waits before it goes again.
    fn resend_interval(tries: u32) -> Millis {
        RESEND_AFTER << tries.saturating_sub(1).min(4)
    }

    /// When `transmit` next has something to send, or the session is due to
    /// be found dead.
    pub fn next_deadline(&self) -> Millis {
        if !self.loose_chunks.is_empty()
            || self
                .receive_flows
                .values()
                .any(|flow| flow.acknowledgement_due)
            || self
                .moving
                .as_ref()
                .is_some_and(|moving| moving.sent_at.is_none())
        {
            return 0;
        }
        let mut deadline = self
            .last_sent
            .saturating_add(KEEPALIVE)
            .min(self.last_heard.saturating_add(SILENCE_LIMIT + 1));
        for fragment in self
            .send_flows
            .values()
            .flat_map(|flow| flow.unacked.iter())
        {
            let due = match fragment.sent_at {
                None => 0,
                Some(sent_at) => sent_at.saturating_add(Self::resend_interval(fragment.tries)),
            };
            deadline = deadline.min(due);
        }
        deadline
    }

    /// Builds the datagrams that are due: acknowledgements, new and overdue
    /// fragments, and a ping when the session has been quiet.
    pub fn transmit(&mut self, now: Millis, out: &mut VecDeque<(SocketAddr, Vec<u8>)>) {
        if let Some(moving) = &mut self.moving
            && moving.sent_at.is_none()
        {
            moving.sent_at = Some(now);
            let address = moving.address;
            let mut ping = vec![];
            put_chunk(&mut ping, 0x01, &moving.nonce);
            self.seal(address, &ping, now, out);
        }

        let mut chunks: Vec<Vec<u8>> = std::mem::take(&mut self.loose_chunks);

        let mut done = vec![];
        for (&id, flow) in &mut self.receive_flows {
            if !flow.acknowledgement_due {
                continue;
            }
            flow.acknowledgement_due = false;
            let mut payload = vec![];
            put_vlu(&mut payload, id);
            put_vlu(&mut payload, 0x7f);
            put_vlu(&mut payload, flow.cumulative);
            // Every waiting sequence number is past `cumulative + 1`, which
            // is missing, so none of this overflows.
            let mut position = flow.cumulative.saturating_add(1);
            let mut sequences = flow.waiting.keys().copied().peekable();
            while let Some(first) = sequences.next() {
                let mut last = first;
                while let Some(next) = sequences.next_if(|&next| Some(next) == last.checked_add(1))
                {
                    last = next;
                }
                put_vlu(
                    &mut payload,
                    first.saturating_sub(position).saturating_sub(1),
                );
                put_vlu(&mut payload, last - first);
                position = last.saturating_add(1);
            }
            let mut chunk = vec![];
            put_chunk(&mut chunk, 0x51, &payload);
            chunks.push(chunk);
            if flow.finished && flow.waiting.is_empty() {
                done.push(id);
            }
        }
        // A finished flow is kept just long enough to acknowledge its end;
        // a repeat of that end finds no flow and is dropped.
        for id in done {
            self.receive_flows.remove(&id);
        }

        for (&id, flow) in &mut self.send_flows {
            let Some(first_unacked) = flow.unacked.front().map(|fragment| fragment.sequence) else {
                continue;
            };
            for fragment in &mut flow.unacked {
                let due = match fragment.sent_at {
                    None => true,
                    Some(sent_at) => {
                        now.saturating_sub(sent_at) >= Self::resend_interval(fragment.tries)
                    }
                };
                if !due {
                    continue;
                }
                fragment.sent_at = Some(now);
                fragment.tries += 1;

                let mut payload = vec![];
                let options = !flow.acknowledged;
                payload.push(fragment.flags | if options { FLAG_OPTIONS } else { 0 });
                put_vlu(&mut payload, id);
                put_vlu(&mut payload, fragment.sequence);
                put_vlu(&mut payload, fragment.sequence - (first_unacked - 1));
                if options {
                    put_vlu_bytes(&mut payload, &flow.signature);
                    if let Some(association) = flow.association {
                        put_vlu(&mut payload, 1 + vlu_len(association) as u64);
                        payload.push(0x0a);
                        put_vlu(&mut payload, association);
                    }
                    payload.push(0);
                }
                payload.extend_from_slice(&fragment.data);
                let mut chunk = vec![];
                put_chunk(&mut chunk, 0x10, &payload);
                chunks.push(chunk);
            }
        }

        if chunks.is_empty() && now.saturating_sub(self.last_sent) >= KEEPALIVE {
            let mut chunk = vec![];
            put_chunk(&mut chunk, 0x01, &[]);
            chunks.push(chunk);
        }

        if tracing::enabled!(tracing::Level::TRACE) {
            for chunk in &chunks {
                let shown = &chunk[3..chunk.len().min(TRACE_BYTES + 3)];
                tracing::trace!(
                    "session {:08x} -> {:02x} [{}] {}",
                    self.near_id,
                    chunk[0],
                    chunk.len() - 3,
                    hex(shown)
                );
            }
        }

        let mut packet: Vec<u8> = vec![];
        for chunk in chunks {
            if !packet.is_empty() && packet.len() + chunk.len() > MAX_PACKET {
                self.seal(self.address, &packet, now, out);
                packet.clear();
            }
            packet.extend_from_slice(&chunk);
        }
        if !packet.is_empty() {
            self.seal(self.address, &packet, now, out);
        }
    }

    fn seal(
        &mut self,
        to: SocketAddr,
        chunks: &[u8],
        now: Millis,
        out: &mut VecDeque<(SocketAddr, Vec<u8>)>,
    ) {
        // Time critical, a timestamp, and which end of the session this is.
        let mut flags = 0x88 | if self.responder { 0x02 } else { 0x01 };
        let mut packet = Vec::with_capacity(chunks.len() + 5);
        // Timestamps count in units of four milliseconds.
        let echo = self
            .far_time
            .map(|(time, heard_at)| time.wrapping_add((now.saturating_sub(heard_at) / 4) as u16));
        if echo.is_some() {
            flags |= 0x04;
        }
        packet.push(flags);
        put_u16(&mut packet, (now / 4) as u16);
        if let Some(echo) = echo {
            put_u16(&mut packet, echo);
        }
        packet.extend_from_slice(chunks);
        out.push_back((to, self.encrypt.seal(self.far_id, &packet)));
        self.last_sent = now;
    }
}

impl ReceiveFlow {
    /// Takes a fragment in, returning the messages it completes.
    fn take_in(&mut self, sequence: u64, offset: u64, flags: u8, data: &[u8]) -> Vec<Vec<u8>> {
        let mut messages = vec![];

        // Everything up to the forward sequence number has been
        // acknowledged or given up on by the sender.
        let forward = sequence.saturating_sub(offset);
        if forward > self.cumulative {
            self.cumulative = forward;
            self.waiting = match forward.checked_add(1) {
                Some(next) => self.waiting.split_off(&next),
                None => BTreeMap::new(),
            };
            self.partial = None;
        }
        if sequence <= self.cumulative {
            return messages;
        }
        let next = self.cumulative.checked_add(1);
        if Some(sequence) != next
            && self.waiting.len() >= MAX_WAITING_FRAGMENTS
            && !self.waiting.contains_key(&sequence)
        {
            tracing::debug!("too many fragments past a gap, fragment {sequence} dropped");
            return messages;
        }
        self.waiting.insert(sequence, (flags, data.to_vec()));

        while let Some(next) = self.cumulative.checked_add(1)
            && let Some((flags, data)) = self.waiting.remove(&next)
        {
            self.cumulative = next;
            if flags & FLAG_FINAL != 0 {
                self.finished = true;
            }
            if flags & FLAG_ABANDON != 0 {
                self.partial = None;
                continue;
            }
            if flags & FLAG_BEFORE == 0 {
                self.partial = Some(data);
            } else if let Some(partial) = &mut self.partial {
                partial.extend_from_slice(&data);
            } else {
                // The start of this message was given up on.
                continue;
            }
            if self
                .partial
                .as_ref()
                .is_some_and(|partial| partial.len() > MAX_MESSAGE_SIZE)
            {
                tracing::debug!("a message over {MAX_MESSAGE_SIZE} bytes dropped");
                self.partial = None;
                continue;
            }
            if flags & FLAG_AFTER == 0
                && let Some(message) = self.partial.take()
            {
                messages.push(message);
            }
        }
        messages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Session, Session) {
        let a_address: SocketAddr = "127.0.0.1:1000".parse().unwrap();
        let b_address: SocketAddr = "127.0.0.1:2000".parse().unwrap();
        let config = |near_id, far_id, address, encrypt, decrypt, responder| SessionConfig {
            near_id,
            far_id,
            address,
            encrypt,
            decrypt,
            responder,
            peer_id: None,
            near_nonce: [0; 32],
            far_nonce: [0; 32],
        };
        let a = Session::new(config(1, 2, b_address, [1; 16], [2; 16], false), 0);
        let b = Session::new(config(2, 1, a_address, [2; 16], [1; 16], true), 0);
        (a, b)
    }

    /// Delivers the datagrams queued by `from` to `to`, dropping the ones
    /// whose index is in `lose`.
    fn carry(
        from: &mut Session,
        to: &mut Session,
        now: Millis,
        lose: &[usize],
    ) -> Vec<FlowMessage> {
        let mut out = VecDeque::new();
        from.transmit(now, &mut out);
        let mut messages = vec![];
        for (index, (_, datagram)) in out.into_iter().enumerate() {
            if lose.contains(&index) {
                continue;
            }
            let packet = to.open(&datagram).unwrap();
            // Each session's address is the far end's, where this came from.
            let sender = to.address;
            let received = to.receive(&packet, sender, now).unwrap();
            messages.extend(received.messages);
        }
        messages
    }

    /// A plain packet holding the given chunks, as the far end of `pair`'s
    /// first session would send it.
    fn packet(chunks: &[(u8, &[u8])]) -> Vec<u8> {
        let mut packet = vec![0x89];
        put_u16(&mut packet, 0);
        for &(kind, payload) in chunks {
            put_chunk(&mut packet, kind, payload);
        }
        packet
    }

    /// A user data chunk's payload.
    fn data(flags: u8, flow: u64, sequence: u64, offset: u64, body: &[u8]) -> Vec<u8> {
        let mut payload = vec![flags];
        put_vlu(&mut payload, flow);
        put_vlu(&mut payload, sequence);
        put_vlu(&mut payload, offset);
        if flags & FLAG_OPTIONS != 0 {
            put_vlu_bytes(&mut payload, b"\x00TC");
            payload.push(0);
        }
        payload.extend_from_slice(body);
        payload
    }

    #[test]
    fn a_message_crosses_in_fragments() {
        let (mut a, mut b) = pair();
        let flow = a.open_flow(b"\x00TC\x04\x00", None);
        let long: Vec<u8> = (0..5000u32).map(|i| i as u8).collect();
        a.send(flow, b"short");
        a.send(flow, &long);

        let messages = carry(&mut a, &mut b, 10, &[]);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].data, b"short");
        assert_eq!(&*messages[0].signature, b"\x00TC\x04\x00");
        assert_eq!(messages[1].data, long);

        // The acknowledgement empties the sender's queue.
        assert!(a.has_work());
        carry(&mut b, &mut a, 20, &[]);
        assert!(!a.has_work());
    }

    #[test]
    fn a_lost_datagram_is_sent_again() {
        let (mut a, mut b) = pair();
        let flow = a.open_flow(b"\x00TC\x04\x00", None);
        let long: Vec<u8> = (0..5000u32).map(|i| (i * 7) as u8).collect();
        a.send(flow, &long);

        // The second datagram of the message is lost.
        assert!(carry(&mut a, &mut b, 10, &[1]).is_empty());
        // The acknowledgement names the gap, and the fragment goes again at once.
        carry(&mut b, &mut a, 20, &[]);
        let messages = carry(&mut a, &mut b, 30, &[]);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].data, long);
        carry(&mut b, &mut a, 40, &[]);
        assert!(!a.has_work());
    }

    #[test]
    fn a_fragment_resent_just_now_is_not_resent_on_the_next_acknowledgement() {
        let (mut a, mut b) = pair();
        let flow = a.open_flow(b"\x00TC\x04\x00", None);
        let long: Vec<u8> = (0..5000u32).map(|i| (i * 3) as u8).collect();
        a.send(flow, &long);

        // The second datagram is lost, and its gap reported.
        carry(&mut a, &mut b, 10, &[1]);
        let mut acknowledgement = VecDeque::new();
        b.transmit(20, &mut acknowledgement);
        let (_, acknowledgement) = acknowledgement.pop_front().unwrap();
        let packet = a.open(&acknowledgement).unwrap();
        let sender = a.address;
        a.receive(&packet, sender, 20).unwrap();
        let mut resent = VecDeque::new();
        a.transmit(20, &mut resent);
        assert!(!resent.is_empty());

        // The same report again, a moment later, sends nothing new.
        a.receive(&packet, sender, 21).unwrap();
        let mut again = VecDeque::new();
        a.transmit(21, &mut again);
        assert!(again.is_empty());
    }

    #[test]
    fn an_answering_flow_names_the_one_it_answers() {
        let (mut a, mut b) = pair();
        let flow = a.open_flow(b"\x00TC\x04\x00", None);
        a.send(flow, b"ask");
        let asked = carry(&mut a, &mut b, 10, &[]);
        let answer = b.open_flow(b"\x00TC\x04\x00", Some(asked[0].flow));
        b.send(answer, b"answer");
        let answered = carry(&mut b, &mut a, 20, &[]);
        assert_eq!(answered[0].data, b"answer");
        assert_eq!(answered[0].association, Some(flow));
    }

    #[test]
    fn cut_short_and_garbage_packets_are_dropped() {
        let (mut a, _) = pair();
        let from: SocketAddr = "127.0.0.1:3000".parse().unwrap();
        let before = a.address;
        assert!(a.receive(&[], from, 1).is_none());
        assert!(a.receive(&[0x89], from, 1).is_none());
        assert!(
            a.receive(&[0x89, 0, 0, 0x10, 0x00, 0x09, 1], from, 1)
                .is_none()
        );
        assert_eq!(a.address, before);

        // Every prefix and a spread of garbage: no panic.
        let whole = packet(&[(0x10, &data(FLAG_OPTIONS, 2, 1, 1, b"hi"))]);
        for len in 0..whole.len() {
            let _ = a.receive(&whole[..len], from, 1);
        }
        let mut state = 0x1234_5678u32;
        for _ in 0..2000 {
            let len = (state % 64) as usize;
            let garbage: Vec<u8> = (0..len)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state as u8
                })
                .collect();
            let _ = a.receive(&garbage, from, 1);
            let mut out = VecDeque::new();
            a.transmit(1, &mut out);
        }
    }

    #[test]
    fn a_malformed_chunk_does_not_move_the_session() {
        let (mut a, _) = pair();
        let from: SocketAddr = "127.0.0.1:3000".parse().unwrap();
        let before = a.address;
        // An acknowledgement whose flow id is cut short.
        let received = a.receive(&packet(&[(0x51, &[0x80])]), from, 1).unwrap();
        assert!(received.messages.is_empty());
        assert_eq!(a.address, before);
    }

    #[test]
    fn a_move_is_followed_only_once_a_ping_there_is_answered() {
        let (mut a, b) = pair();
        let from: SocketAddr = "127.0.0.1:3000".parse().unwrap();
        let before = a.address;

        // A packet that closes the session moves nothing and probes nothing.
        a.receive(&packet(&[(0x4c, &[])]), from, 1).unwrap();
        assert_eq!(a.address, before);
        assert!(a.moving.is_none());
        a.closed = false;

        // A packet from a new address: the session stays, and pings there.
        a.receive(&packet(&[(0x01, &[])]), from, 2).unwrap();
        assert_eq!(a.address, before);
        let mut out = VecDeque::new();
        a.transmit(2, &mut out);
        let (to, ping) = out.pop_front().unwrap();
        assert_eq!(to, from);
        let ping = b.open(&ping).unwrap();
        let (_, chunks) = split_packet(&ping).unwrap();
        assert_eq!(chunks[0].0, 0x01);
        let nonce = chunks[0].1.to_vec();
        // The ping's answer goes where the session still is.
        assert!(out.iter().all(|(to, _)| *to == before));

        // A wrong answer, or the right one from elsewhere, moves nothing.
        a.receive(&packet(&[(0x41, b"\0\0\0\0\0\0\0\0")]), from, 3)
            .unwrap();
        a.receive(
            &packet(&[(0x41, &nonce)]),
            "127.0.0.1:4000".parse().unwrap(),
            3,
        );
        assert_eq!(a.address, before);
        // The answer from the new address does.
        a.receive(&packet(&[(0x41, &nonce)]), from, 4).unwrap();
        assert_eq!(a.address, from);
        assert!(a.moving.is_none());
    }

    #[test]
    fn huge_numbers_are_dropped_without_panicking() {
        let (mut a, _) = pair();
        let from = a.address;
        let max = u64::MAX;
        // A VLU longer than 64 bits.
        let too_long = [0xff; 11];
        a.receive(&packet(&[(0x10, &too_long), (0x51, &too_long)]), from, 1);

        // Sequence numbers at the very top of the range.
        a.receive(
            &packet(&[(0x10, &data(FLAG_OPTIONS, 2, max, 0, b"x"))]),
            from,
            1,
        );
        a.receive(
            &packet(&[(0x10, &data(FLAG_OPTIONS, 3, max, max, b"x"))]),
            from,
            1,
        );
        a.receive(
            &packet(&[(0x10, &data(FLAG_OPTIONS, 4, max, 1, b"x"))]),
            from,
            1,
        );
        a.receive(
            &packet(&[(0x10, &data(FLAG_OPTIONS, 4, max - 1, 0, b"x"))]),
            from,
            1,
        );
        // A "next user data" chunk after the last sequence number.
        a.receive(
            &packet(&[(0x10, &data(FLAG_OPTIONS, 5, max, max, b"x")), (0x11, &[0])]),
            from,
            1,
        );

        // Acknowledgements whose ranges run off the end.
        let flow = a.open_flow(b"\x00TC", None);
        a.send(flow, b"pending");
        let mut out = VecDeque::new();
        a.transmit(1, &mut out);
        for cumulative in [max, max - 1, max - 2] {
            let mut ack = vec![];
            put_vlu(&mut ack, flow);
            put_vlu(&mut ack, 0x7f);
            put_vlu(&mut ack, cumulative);
            let mut ranged = ack.clone();
            put_vlu(&mut ranged, max);
            put_vlu(&mut ranged, max);
            let mut bitmap = ack.clone();
            bitmap.extend_from_slice(&[0xff; 4]);
            a.receive(&packet(&[(0x51, &ranged), (0x50, &bitmap)]), from, 2);
        }
        a.transmit(3, &mut out);
    }

    #[test]
    fn out_of_order_fragments_are_capped() {
        let (mut a, _) = pair();
        let from = a.address;
        // Fragment 1 is missing.
        a.receive(
            &packet(&[(0x10, &data(FLAG_OPTIONS, 2, 2, 2, b"x"))]),
            from,
            1,
        );
        for sequence in 3..(MAX_WAITING_FRAGMENTS as u64 + 100) {
            a.receive(
                &packet(&[(0x10, &data(0, 2, sequence, sequence, b"x"))]),
                from,
                1,
            );
        }
        assert_eq!(a.receive_flows[&2].waiting.len(), MAX_WAITING_FRAGMENTS);
        // The fragment that fills the gap still gets in.
        let received = a
            .receive(&packet(&[(0x10, &data(0, 2, 1, 1, b"x"))]), from, 1)
            .unwrap();
        assert_eq!(received.messages.len(), MAX_WAITING_FRAGMENTS + 1);
        assert!(a.receive_flows[&2].waiting.is_empty());
    }

    #[test]
    fn receiving_flows_are_capped() {
        let (mut a, _) = pair();
        let from = a.address;
        for flow in 0..(MAX_RECEIVE_FLOWS as u64 + 10) {
            a.receive(
                &packet(&[(0x10, &data(FLAG_OPTIONS | FLAG_AFTER, flow, 1, 1, b"x"))]),
                from,
                1,
            );
        }
        assert_eq!(a.receive_flows.len(), MAX_RECEIVE_FLOWS);
    }

    #[test]
    fn an_oversized_message_is_dropped() {
        let (mut a, _) = pair();
        let from = a.address;
        let piece = vec![0u8; 60_000];
        let mut sequence = 1;
        let mut flags = FLAG_OPTIONS | FLAG_AFTER;
        while sequence * piece.len() as u64 <= MAX_MESSAGE_SIZE as u64 + 60_000 {
            a.receive(
                &packet(&[(0x10, &data(flags, 2, sequence, sequence, &piece))]),
                from,
                1,
            );
            flags = FLAG_BEFORE | FLAG_AFTER;
            sequence += 1;
        }
        assert!(a.receive_flows[&2].partial.is_none());
        // The end of it is dropped too, and the next message comes through.
        let end = a
            .receive(
                &packet(&[(0x10, &data(FLAG_BEFORE, 2, sequence, 1, b"end"))]),
                from,
                1,
            )
            .unwrap();
        assert!(end.messages.is_empty());
        let next = a
            .receive(
                &packet(&[(0x10, &data(0, 2, sequence + 1, 1, b"next"))]),
                from,
                1,
            )
            .unwrap();
        assert_eq!(next.messages[0].data, b"next");
    }
}
