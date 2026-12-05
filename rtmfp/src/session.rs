//! An open session: its keys, its flows in both directions, and the chunks
//! that carry them (RFC 7016 sections 2.3.11 to 2.3.16 and 3.6).

use crate::Millis;
use crate::crypto;
use crate::util::{Reader, put_chunk, put_u16, put_vlu, put_vlu_bytes, vlu_len};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;

/// The largest plain packet this end sends.
const MAX_PACKET: usize = 1180;
/// The most user data put in one fragment.
const MAX_FRAGMENT: usize = 1024;
/// How long a fragment waits for an acknowledgement before it is sent again.
const RESEND_AFTER: Millis = 500;
/// A fragment sent this many times without an answer ends the session.
const MAX_TRIES: u32 = 12;
/// A quiet session sends a ping this often.
const KEEPALIVE: Millis = 5_000;
/// A session that receives nothing for this long is considered dead.
const SILENCE_LIMIT: Millis = 95_000;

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
    signature: Vec<u8>,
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
    pub signature: Vec<u8>,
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
    /// Chunk types this end does not handle, for the log.
    pub unknown: Vec<(u8, Vec<u8>)>,
}

pub struct Session {
    pub near_id: u32,
    pub far_id: u32,
    pub address: SocketAddr,
    encrypt: [u8; 16],
    decrypt: [u8; 16],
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
    last_heard: Millis,
    last_sent: Millis,
    pub closed: bool,
    /// When set, a line for every chunk that comes in or goes out.
    pub trace: Option<Vec<String>>,
    /// How many bytes of each chunk a trace line shows.
    pub trace_bytes: usize,
}

impl Session {
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        near_id: u32,
        far_id: u32,
        address: SocketAddr,
        encrypt: [u8; 16],
        decrypt: [u8; 16],
        responder: bool,
        peer_id: Option<[u8; 32]>,
        nonces: ([u8; 32], [u8; 32]),
        now: Millis,
    ) -> Self {
        Self {
            near_id,
            far_id,
            address,
            encrypt,
            decrypt,
            responder,
            peer_id,
            near_nonce: nonces.0,
            far_nonce: nonces.1,
            far_time: None,
            send_flows: BTreeMap::new(),
            receive_flows: BTreeMap::new(),
            next_flow: 2,
            trace: None,
            trace_bytes: 40,
            loose_chunks: vec![],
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
        crypto::open(&self.decrypt, datagram)
    }

    /// Takes in a decrypted packet.
    pub fn receive(&mut self, packet: &[u8], from: SocketAddr, now: Millis) -> Option<Received> {
        let mut received = Received::default();
        let mut reader = Reader::new(packet);
        let flags = reader.u8()?;
        if flags & 0x08 != 0 {
            self.far_time = Some((reader.u16()?, now));
        }
        if flags & 0x04 != 0 {
            reader.u16()?;
        }
        self.last_heard = now;
        // The far end may move (a rebound NAT mapping); follow it.
        self.address = from;

        // The flow, sequence number and offset of the last user data chunk,
        // which a "next user data" chunk counts on from.
        let mut previous: Option<(u64, u64, u64)> = None;

        while let Some(kind) = reader.u8() {
            if kind == 0xff || kind == 0x00 {
                break;
            }
            let len = usize::from(reader.u16()?);
            let payload = reader.bytes(len)?;
            if let Some(trace) = &mut self.trace {
                let shown = &payload[..payload.len().min(self.trace_bytes)];
                trace.push(format!("<- {kind:02x} [{len}] {}", crate::util::hex(shown)));
            }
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
                                    0x00 => signature = Some(option.to_vec()),
                                    0x0a => association = Reader::new(&option[1..]).vlu(),
                                    _ => {}
                                }
                            }
                        }
                        (flow_id, sequence, offset)
                    } else {
                        let (flow_id, sequence, offset) = previous?;
                        (flow_id, sequence + 1, offset + 1)
                    };
                    previous = Some((flow_id, sequence, offset));

                    let flow = match self.receive_flows.entry(flow_id) {
                        Entry::Occupied(flow) => flow.into_mut(),
                        Entry::Vacant(vacant) => {
                            // A flow opens with its metadata; without it this
                            // is the tail of one already closed.
                            let Some(signature) = signature else {
                                continue;
                            };
                            vacant.insert(ReceiveFlow {
                                signature,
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
                            signature: flow.signature.clone(),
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
                    let mut received_past: Vec<(u64, u64)> = vec![];
                    let mut position = cumulative + 1;
                    if kind == 0x51 {
                        while !chunk.is_empty() {
                            let holes = chunk.vlu()? + 1;
                            let run = chunk.vlu()? + 1;
                            received_past.push((position + holes, position + holes + run - 1));
                            position += holes + run;
                        }
                    } else {
                        // A bitmap: the sequence number after the cumulative
                        // one is missing by definition, then a bit each.
                        position += 1;
                        while let Some(bits) = chunk.u8() {
                            for bit in 0..8 {
                                if bits & (1 << bit) != 0 {
                                    received_past.push((position, position));
                                }
                                position += 1;
                            }
                        }
                    }
                    if let Some(flow) = self.send_flows.get_mut(&flow_id) {
                        flow.acknowledged = true;
                        let highest = received_past.last().map(|range| range.1);
                        flow.unacked.retain_mut(|fragment| {
                            if fragment.sequence <= cumulative
                                || received_past.iter().any(|&(first, last)| {
                                    (first..=last).contains(&fragment.sequence)
                                })
                            {
                                return false;
                            }
                            if highest.is_some_and(|highest| fragment.sequence < highest) {
                                // Something sent after it arrived: it was lost.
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
                other => received.unknown.push((other, payload.to_vec())),
            }
        }
        Some(received)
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
    }

    /// Builds the datagrams that are due: acknowledgements, new and overdue
    /// fragments, and a ping when the session has been quiet.
    pub fn transmit(&mut self, now: Millis, out: &mut VecDeque<(SocketAddr, Vec<u8>)>) {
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
            let mut position = flow.cumulative + 1;
            let mut sequences = flow.waiting.keys().copied().peekable();
            while let Some(first) = sequences.next() {
                let mut last = first;
                while sequences.peek() == Some(&(last + 1)) {
                    last = sequences.next().unwrap();
                }
                put_vlu(&mut payload, first - position - 1);
                put_vlu(&mut payload, last - first);
                position = last + 1;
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
                        now.saturating_sub(sent_at)
                            >= RESEND_AFTER << fragment.tries.saturating_sub(1).min(4)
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

        if let Some(trace) = &mut self.trace {
            for chunk in &chunks {
                let shown = &chunk[3..chunk.len().min(self.trace_bytes.saturating_add(3))];
                trace.push(format!(
                    "-> {:02x} [{}] {}",
                    chunk[0],
                    chunk.len() - 3,
                    crate::util::hex(shown)
                ));
            }
        }

        let mut packet: Vec<u8> = vec![];
        for chunk in chunks {
            if !packet.is_empty() && packet.len() + chunk.len() > MAX_PACKET {
                self.seal(&packet, now, out);
                packet.clear();
            }
            packet.extend_from_slice(&chunk);
        }
        if !packet.is_empty() {
            self.seal(&packet, now, out);
        }
    }

    fn seal(&mut self, chunks: &[u8], now: Millis, out: &mut VecDeque<(SocketAddr, Vec<u8>)>) {
        // Time critical, a timestamp, and which end of the session this is.
        let mut flags = 0x88 | if self.responder { 0x02 } else { 0x01 };
        let mut packet = vec![];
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
        out.push_back((
            self.address,
            crypto::seal(&self.encrypt, self.far_id, &packet),
        ));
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
            self.waiting = self.waiting.split_off(&(forward + 1));
            self.partial = None;
        }
        if sequence <= self.cumulative {
            return messages;
        }
        self.waiting.insert(sequence, (flags, data.to_vec()));

        while let Some((flags, data)) = self.waiting.remove(&(self.cumulative + 1)) {
            self.cumulative += 1;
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
        let a = Session::new(
            1,
            2,
            b_address,
            [1; 16],
            [2; 16],
            false,
            None,
            ([0; 32], [0; 32]),
            0,
        );
        let b = Session::new(
            2,
            1,
            a_address,
            [2; 16],
            [1; 16],
            true,
            None,
            ([0; 32], [0; 32]),
            0,
        );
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
            let received = to.receive(&packet, from.address, now).unwrap();
            messages.extend(received.messages);
        }
        messages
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
        assert_eq!(messages[0].signature, b"\x00TC\x04\x00");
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
}
