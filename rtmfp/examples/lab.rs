//! `lab URL [SECONDS] [GROUPSPEC]` connects to an RTMFP server, joins a group
//! if one is given, sends a value to each neighbor it gets there, and
//! prints what happens.
//!
//! A bench tool for working on the protocol against a real server and real
//! players.

use ruffle_rtmfp::util::hex;
use ruffle_rtmfp::{Config, Connection, Event};
use std::io::Read;
use std::net::{ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

/// `{type: "hello", list: [1, "two", 3.5], n: 7}` in AMF3, behind the AMF0
/// marker that switches to it: what Flash Player sends for that object.
fn hello() -> Vec<u8> {
    // LAB_VALUE, in hexadecimal, stands in for the value when it is set.
    if let Ok(text) = std::env::var("LAB_VALUE") {
        return (0..text.len() / 2)
            .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
    }
    let mut value = vec![0x11, 0x0a, 0x0b, 0x01];
    value.extend_from_slice(b"\x09type\x06\x0bhello");
    value.extend_from_slice(b"\x09list\x09\x07\x01\x04\x01\x06\x07two");
    value.extend_from_slice(&[0x05, 0x40, 0x0c, 0, 0, 0, 0, 0, 0]);
    value.extend_from_slice(b"\x03n\x04\x07\x01");
    value
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let url = arguments
        .next()
        .expect("usage: lab URL [SECONDS] [GROUPSPEC]");
    let seconds: u64 = arguments.next().map_or(10, |text| text.parse().unwrap());
    let groupspec = arguments.next();

    // rtmfp://host[:port]/app
    let rest = url.strip_prefix("rtmfp://").expect("an rtmfp:// address");
    let (host, app) = rest.split_once('/').unwrap_or((rest, ""));
    let host = if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:1935")
    };
    let server = host
        .to_socket_addrs()
        .unwrap()
        .find(|address| address.is_ipv4())
        .expect("an IPv4 address for the server");

    let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
    // The address this machine reaches the server from, with the port of
    // the socket in use: where a peer on the same network can find it.
    let probe = UdpSocket::bind("0.0.0.0:0").unwrap();
    probe.connect(server).unwrap();
    let mut local = probe.local_addr().unwrap();
    local.set_port(socket.local_addr().unwrap().port());

    let mut urandom = std::fs::File::open("/dev/urandom").unwrap();
    let config = Config {
        url: url.clone(),
        app: app.to_string(),
        swf_url: String::new(),
        page_url: String::new(),
        flash_version: "MAC 32,0,0,465".to_string(),
        local_addresses: vec![local],
        verbose: true,
        trace_bytes: 40,
    };
    let start = Instant::now();
    let now = || start.elapsed().as_millis() as u64;
    let mut connection = Connection::new(
        config,
        server,
        Box::new(move |bytes| urandom.read_exact(bytes).unwrap()),
        now(),
    );
    println!("peer id {}", hex(&connection.peer_id()));

    // LAB_SEND_DELAY: wait this many milliseconds after a neighbor connects
    // before sending to it, as a player that only acts once a frame would.
    let delay: Option<u64> = std::env::var("LAB_SEND_DELAY")
        .ok()
        .map(|text| text.parse().unwrap());
    let mut send_at: Option<(u64, ruffle_rtmfp::GroupId)> = None;

    let mut buffer = [0u8; 2048];
    while now() < seconds * 1000 {
        if let Some((at, group)) = send_at
            && now() >= at
        {
            send_at = None;
            let count = connection.send_to_all_neighbors(group, &hello(), now());
            println!("{:6} sent to {count} neighbor(s), after a delay", now());
        }
        while let Some((to, datagram)) = connection.poll_transmit() {
            if let Err(error) = socket.send_to(&datagram, to) {
                println!("{:6} cannot send to {to}: {error}", now());
            }
        }
        while let Some(event) = connection.poll_event() {
            match event {
                Event::Message { session, message } => println!(
                    "{:6} message on session {session:08x} flow {} ({}, answers {:?}): {}",
                    now(),
                    message.flow,
                    hex(&message.signature),
                    message.association,
                    hex(&message.data)
                ),
                Event::Trace(text) => println!("{:6} {text}", now()),
                Event::Connected { info } => {
                    println!("{:6} connected: {info:?}", now());
                    if let Some(spec) = &groupspec {
                        connection.join_group(spec, now());
                    }
                }
                Event::GroupJoined { group } => {
                    println!("{:6} in group {}", now(), hex(&group));
                }
                Event::NeighborConnected { group, peer_id } => {
                    println!("{:6} neighbor connected: {}", now(), hex(&peer_id));
                    if let Some(delay) = delay {
                        send_at = Some((now() + delay, group));
                    } else if std::env::var("LAB_SEND_AFTER").is_err() {
                        let count = connection.send_to_all_neighbors(group, &hello(), now());
                        println!("{:6} sent to {count} neighbor(s)", now());
                    }
                }
                Event::NeighborDisconnected { peer_id, .. } => {
                    println!("{:6} neighbor disconnected: {}", now(), hex(&peer_id));
                }
                Event::GroupMessage { group, from, data } => {
                    if std::env::var("LAB_SEND_AFTER").is_ok() {
                        let count = connection.send_to_all_neighbors(group, &hello(), now());
                        println!("{:6} sent to {count} neighbor(s), after theirs", now());
                    }
                    println!(
                        "{:6} from neighbor {}: {}{}",
                        now(),
                        hex(&from[..4]),
                        hex(&data),
                        if data == hello() {
                            " (the hello object)"
                        } else {
                            ""
                        }
                    );
                }
                Event::PeerOpened {
                    session,
                    peer_id,
                    initiator,
                } => println!(
                    "{:6} session {session:08x} opened with peer {} ({})",
                    now(),
                    hex(&peer_id),
                    if initiator {
                        "started here"
                    } else {
                        "started there"
                    }
                ),
                other => println!("{:6} {other:?}", now()),
            }
        }
        let wait = connection.next_timeout(now()).saturating_sub(now()).max(1);
        socket
            .set_read_timeout(Some(Duration::from_millis(wait)))
            .unwrap();
        match socket.recv_from(&mut buffer) {
            Ok((len, from)) => connection.handle_datagram(from, &buffer[..len], now()),
            Err(_) => connection.handle_timeout(now()),
        }
    }
    connection.close(now());
    while let Some((to, datagram)) = connection.poll_transmit() {
        let _ = socket.send_to(&datagram, to);
    }
}
