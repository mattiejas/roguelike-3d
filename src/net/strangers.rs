//! What someone without the password can do to the Host by sending whatever they like.
//!
//! The network libraries as they were published fell over in several ways, which the copies in
//! `vendor/` fix. A test here that fails after dropping a copy says what is still needed.

use std::{
    collections::HashSet,
    net::{SocketAddr, UdpSocket},
    time::Duration,
};

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet::{
    RenetChannelsExt,
    netcode::ServerAuthentication,
    renet::{ConnectionConfig, DefaultChannel, RenetClient, RenetServer},
};
use renetcode::{
    ClientAuthentication, ConnectToken, NetcodeClient, NetcodeServer, ServerConfig, ServerResult,
};

use super::{
    link::{PROTOCOL, clock},
    testing::*,
};

/// Longer than anyone plays, for how long a request says it is good.
const FAR_OFF: u64 = 1_000_000_000;
/// As often as an ordinary joiner speaks.
const TICK: Duration = Duration::from_millis(250);
/// The kinds of packet of the lower library: request, denied, challenge, response, keep-alive,
/// payload, disconnect, and one that doesn't exist.
const KINDS: u8 = 8;

fn hosting() -> App {
    computer(&["--host", "--port", "0", "--password", "skates"])
}

/// A friend with the password still gets in and sees the Host.
fn a_friend_gets_in(host: &mut App) {
    let mut friend = joining(host, &["--password", "skates"]);
    until(&mut [host, &mut friend], "the friend is in", |all| {
        all.iter_mut().all(|app| players(app).len() == 2)
    });
    assert_eq!((ended(host), ended(&friend)), (None, None));
}

/// A token as anyone can make them, because the Host's key is known: the password comes later.
fn token(client: u64, host: SocketAddr) -> ConnectToken {
    // No timeout, as a stranger would have it.
    let (timeout, hosts) = (-1, vec![host]);
    let key = [0; 32];
    ConnectToken::generate(
        clock(),
        PROTOCOL,
        FAR_OFF,
        client,
        timeout,
        hosts,
        None,
        &key,
    )
    .unwrap()
}

fn speaker(connect_token: ConnectToken) -> NetcodeClient {
    let authentication = ClientAuthentication::Secure { connect_token };
    NetcodeClient::new(clock(), authentication).unwrap()
}

/// What this one has to say next: a request, a response or a sign of life.
fn next_packet(speaker: &mut NetcodeClient) -> Vec<u8> {
    let (packet, _) = speaker.update(TICK).expect("it speaks at every tick");
    packet.to_vec()
}

/// Someone on this computer who knows the Host's port but not the password.
struct Stranger {
    socket: UdpSocket,
    speaker: NetcodeClient,
    host: SocketAddr,
}

impl Stranger {
    fn new(client: u64, host: &App) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let host = SocketAddr::from(([127, 0, 0, 1], port(host)));
        let speaker = speaker(token(client, host));
        Self {
            socket,
            speaker,
            host,
        }
    }

    fn send(&self, packet: &[u8]) {
        self.socket.send_to(packet, self.host).unwrap();
    }

    /// Say the next ordinary thing.
    fn speak(&mut self) {
        let packet = next_packet(&mut self.speaker);
        self.send(&packet);
    }

    /// Take in what the Host answered, and say whether that was anything.
    fn listen(&mut self) -> bool {
        let mut heard = false;
        let mut buffer = [0; 2000];
        while let Ok((length, _)) = self.socket.recv_from(&mut buffer) {
            self.speaker.process_packet(&mut buffer[..length]);
            heard = true;
        }
        heard
    }

    /// Whether the Host answers within some frames.
    fn is_answered(&mut self, host: &mut App) -> bool {
        (0..10).any(|_| {
            frame(host);
            self.listen()
        })
    }

    /// Connect as a joiner does, up to where the password is asked.
    fn connect(&mut self, host: &mut App) {
        for _ in 0..100 {
            if self.speaker.is_connected() {
                return;
            }
            self.speak();
            self.is_answered(host);
        }
        panic!("the Host doesn't answer");
    }
}

/// One frame of the Host, and a moment for the packets to go through the system.
fn frame(host: &mut App) {
    host.update();
    std::thread::sleep(Duration::from_millis(1));
}

/// Chance that is the same every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        // Xorshift.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.roll() >> 16) as usize % limit
    }

    fn bytes(&mut self, most: usize) -> Vec<u8> {
        let count = self.below(most + 1);
        (0..count).map(|_| self.roll() as u8).collect()
    }

    /// A real packet with some of it changed, cut off, or added.
    fn spoil(&mut self, packet: &[u8]) -> Vec<u8> {
        let mut spoiled = packet.to_vec();
        match self.below(4) {
            0 => spoiled.truncate(self.below(packet.len() + 1)),
            1 => spoiled.extend(self.bytes(40)),
            // The first bytes say what the rest means.
            2 => {
                let first = self.below(spoiled.len().min(12));
                spoiled[first] = self.roll() as u8;
            }
            _ => {
                for _ in 0..=self.below(4) {
                    let bit = self.below(spoiled.len() * 8);
                    spoiled[bit / 8] ^= 1 << (bit % 8);
                }
            }
        }
        spoiled
    }
}

/// Send this to a Host that a stranger has asked to connect to, before and after they are.
fn survives(packet: &[u8]) {
    let mut host = hosting();
    let mut stranger = Stranger::new(1, &host);
    stranger.speak();
    assert!(stranger.is_answered(&mut host), "the request is answered");
    stranger.send(packet);
    frame(&mut host);
    frame(&mut host);
    stranger.connect(&mut host);
    stranger.send(packet);
    frame(&mut host);
    frame(&mut host);
    drop(stranger);
    a_friend_gets_in(&mut host);
}

/// The kind of a packet and how many bytes its sequence takes share the first byte.
fn packet(kind: u8, sequence_length: u8, rest: &[u8]) -> Vec<u8> {
    let mut packet = vec![kind | sequence_length << 4];
    packet.extend(rest);
    packet
}

#[test]
fn a_sequence_longer_than_there_are_does_not_stop_the_host() {
    survives(&packet(5, 15, &[7; 60]));
}

#[test]
fn a_packet_too_short_for_its_sequence_does_not_stop_the_host() {
    // Enough bytes for a packet, but not for one with a sequence this long.
    survives(&packet(5, 8, &[0; 17]));
}

/// Only builds that check for overflow stopped at this, such as the one `cargo run` makes.
#[test]
fn a_sequence_close_to_the_largest_does_not_stop_the_host() {
    survives(&packet(5, 8, &[0xff; 60]));
}

/// Windows reports a packet that doesn't fit as an error. The Host left the rest for the next
/// frame, so that a few of these in every frame kept it from hearing anyone else.
#[test]
fn packets_that_are_too_large_do_not_keep_the_host_from_hearing_others() {
    let mut host = hosting();
    let mut stranger = Stranger::new(1, &host);
    for _ in 0..30 {
        stranger.send(&[0; 1500]);
    }
    stranger.speak();
    assert!(stranger.is_answered(&mut host));
}

#[test]
fn a_burst_of_requests_locks_nobody_out_for_long() {
    /// As many as the library keeps waiting at once.
    const PLACES: usize = 4096;
    let mut host = hosting();
    // Here first, so that its port isn't one of theirs.
    let mut late = Stranger::new(2, &host);
    // Each request comes from another port, with another token, which makes it another one.
    let mut ports = HashSet::new();
    let to = SocketAddr::from(([127, 0, 0, 1], port(&host)));
    while ports.len() < PLACES + 200 {
        // Few enough at a time for the system to hold on to until the Host reads them.
        for _ in 0..40 {
            let request = next_packet(&mut speaker(token(1, to)));
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.send_to(&request, to).unwrap();
            ports.insert(socket.local_addr().unwrap().port());
        }
        host.update();
    }
    late.speak();
    assert!(!late.is_answered(&mut host), "every place is taken");

    for _ in 0..(6.0 * FPS) as usize {
        host.update();
    }
    a_friend_gets_in(&mut host);
}

fn at(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

/// The lower library's half of a Host, on its own.
fn door() -> NetcodeServer {
    NetcodeServer::new(ServerConfig {
        current_time: clock(),
        max_clients: 7,
        protocol_id: PROTOCOL,
        public_addresses: vec![at(1)],
        authentication: ServerAuthentication::Unsecure,
    })
}

/// Hand the Host this one's next packet, and them its answer.
fn exchange(host: &mut NetcodeServer, speaker: &mut NetcodeClient, address: SocketAddr) {
    let mut packet = next_packet(speaker);
    match host.process_packet(address, &mut packet) {
        ServerResult::PacketToSend { payload, .. }
        | ServerResult::ClientConnected { payload, .. } => {
            speaker.process_packet(payload);
        }
        _ => {}
    }
}

/// Silence is what the Host didn't hear while it listened, not a frame that took long.
#[test]
fn a_long_frame_of_the_host_does_not_drop_who_is_connecting() {
    let mut host = door();
    let mut joiner = speaker(token(1, at(1)));
    exchange(&mut host, &mut joiner, at(2));
    // Their answer came in during this frame, and is read after it.
    host.update(Duration::from_secs(7));
    exchange(&mut host, &mut joiner, at(2));
    assert!(joiner.is_connected());
}

/// Someone who got in twice as the same one kept a place that nothing ever freed.
#[test]
fn nobody_gets_in_twice_under_one_id() {
    let mut host = door();
    let mut first = speaker(token(1, at(1)));
    // The other address asks as the same one, and then answers as someone else.
    let again = token(1, at(1));
    let mut other = token(2, at(1));
    other.client_to_server_key = again.client_to_server_key;
    let (mut again, mut other) = (speaker(again), speaker(other));
    exchange(&mut host, &mut again, at(3));
    for _ in 0..2 {
        exchange(&mut host, &mut first, at(2));
    }
    assert!(first.is_connected());
    for _ in 0..2 {
        exchange(&mut host, &mut other, at(3));
    }
    assert_eq!(host.clients_id(), [1]);
}

/// The upper library's numbers: the first two bits say how long each is.
fn number(value: u64) -> Vec<u8> {
    (value | 3 << 62).to_be_bytes().to_vec()
}

fn slice(channel: DefaultChannel, message: u64, index: u64, count: u64, bytes: &[u8]) -> Vec<u8> {
    let kind = match channel {
        DefaultChannel::Unreliable => 3,
        _ => 2,
    };
    let mut slice = vec![kind];
    slice.extend(number(index));
    slice.push(channel.into());
    for value in [message, index, count, bytes.len() as u64] {
        slice.extend(number(value));
    }
    slice.extend(bytes);
    slice
}

fn connected() -> RenetServer {
    let mut server = RenetServer::new(ConnectionConfig::default());
    server.add_connection(1);
    server
}

/// Whether this one is still welcome after sending these.
fn accepts(packets: &[Vec<u8>]) -> bool {
    let mut server = connected();
    for packet in packets {
        server.process_packet_from(packet, 1).unwrap();
    }
    server.update(Duration::from_secs(4));
    server.is_connected(1)
}

const CHANNELS: [fn() -> DefaultChannel; 3] = [
    || DefaultChannel::Unreliable,
    || DefaultChannel::ReliableUnordered,
    || DefaultChannel::ReliableOrdered,
];

#[test]
fn a_slice_beyond_the_last_one_is_refused() {
    for channel in CHANNELS {
        for index in [2, 3, 1000] {
            assert!(!accepts(&[slice(channel(), 0, index, 2, &[1; 1200])]));
        }
    }
}

#[test]
fn slices_have_to_agree_on_how_many_there_are() {
    for channel in CHANNELS {
        let first = slice(channel(), 0, 0, 2, &[1; 1200]);
        for (index, count) in [(1, 3), (1, 4000), (0, 1), (2, 3)] {
            let next = slice(channel(), 0, index, count, &[1; 1200]);
            assert!(!accepts(&[first.clone(), next]), "{index} of {count}");
        }
        // The ordinary way still works.
        let mut server = connected();
        for packet in [&first, &slice(channel(), 0, 1, 2, &[2; 30])] {
            server.process_packet_from(packet, 1).unwrap();
        }
        let message = server.receive_message(1, channel()).expect("it is whole");
        assert_eq!((message.len(), message[1199], message[1200]), (1230, 1, 2));
    }
}

/// Messages that wait for an earlier one are kept. Empty ones weren't counted.
#[test]
fn messages_do_not_pile_up_behind_one_that_never_comes() {
    for channel in [CHANNELS[1], CHANNELS[2]] {
        let packets: Vec<Vec<u8>> = (0..1000)
            .map(|round| {
                let mut packet = vec![0];
                packet.extend(number(round));
                packet.push(channel().into());
                packet.extend(100u16.to_be_bytes());
                for message in 0..100 {
                    // From one on: the first is never sent.
                    packet.extend(number(round * 100 + message + 1));
                    packet.extend(number(0));
                }
                packet
            })
            .collect();
        assert!(accepts(&packets[..100]), "10,000 may wait");
        assert!(!accepts(&packets), "100,000 may not");
    }
}

/// The Host remembers which packets it got, to say so. Sent backwards with gaps, they made a
/// list without end, too long to send.
#[test]
fn packets_sent_backwards_are_not_all_remembered() {
    let mut server = connected();
    for sequence in (0..4000).rev() {
        let mut packet = vec![1];
        packet.extend(number(sequence * 2));
        packet.push(DefaultChannel::Unreliable.into());
        packet.extend(0u16.to_be_bytes());
        server.process_packet_from(&packet, 1).unwrap();
    }
    let answer = server.get_packets_to_send(1).unwrap();
    assert!(server.is_connected(1));
    assert_eq!(answer.len(), 1);
    assert!(answer[0].len() < 1200);
}

/// Real packets of every kind of the upper library, as a connection makes them.
fn real_packets(config: &ConnectionConfig, dice: &mut Dice) -> Vec<Vec<u8>> {
    let mut client = RenetClient::new(config.clone());
    client.set_connected();
    // Something heard is something to acknowledge.
    for sequence in [3, 4, 9] {
        let mut packet = vec![1];
        packet.extend(number(sequence));
        packet.push(config.server_channels_config[0].channel_id);
        packet.extend(0u16.to_be_bytes());
        client.process_packet(&packet);
    }
    for channel in &config.client_channels_config {
        client.send_message(channel.channel_id, dice.bytes(60));
        client.send_message(channel.channel_id, vec![1; 1201 + dice.below(2000)]);
    }
    client.get_packets_to_send()
}

#[test]
fn spoiled_messages_do_not_stop_the_host() {
    let mut dice = Dice(0x5ca1_ab1e);
    let mut server = connected();
    let mut kinds = HashSet::new();
    for _ in 0..1000 {
        for real in real_packets(&ConnectionConfig::default(), &mut dice) {
            kinds.insert(real[0]);
            let packet = match dice.below(10) {
                0 => real,
                1 => [vec![dice.below(6) as u8], dice.bytes(60)].concat(),
                _ => dice.spoil(&real),
            };
            if !server.is_connected(1) {
                server.remove_connection(1);
                server.add_connection(1);
            }
            server.process_packet_from(&packet, 1).unwrap();
            for channel in CHANNELS {
                while server.receive_message(1, channel()).is_some() {}
            }
            server.get_packets_to_send(1).unwrap();
            server.update(TICK);
        }
    }
    assert_eq!(kinds.len(), 5, "every kind of packet was there");
}

/// The whole way into the Host: strangers who haven't asked, who are connecting, and who are
/// connected but not let in, each throwing whatever they like.
#[test]
fn a_few_thousand_spoiled_packets_do_not_stop_the_host() {
    let mut dice = Dice(0x0dd_ba11);
    let mut host = hosting();
    let channels = host.world().resource::<RepliconChannels>();
    let config = ConnectionConfig {
        server_channels_config: channels.server_configs(),
        client_channels_config: channels.client_configs(),
        ..default()
    };
    let mut thrown = 0;
    for round in 0..60 {
        let mut stranger = Stranger::new(round + 1, &host);
        // Keep what an ordinary joiner says at every step, to spoil later.
        let mut real = vec![next_packet(&mut stranger.speaker)];
        let throw = |stranger: &Stranger, host: &mut App, real: &[Vec<u8>], dice: &mut Dice| {
            for _ in 0..25 {
                let packet = match dice.below(3) {
                    0 => {
                        let kind = dice.below(KINDS as usize) as u8;
                        let length = dice.below(16) as u8;
                        packet(kind, length, &dice.bytes(1300))
                    }
                    _ => {
                        let which = dice.below(real.len());
                        dice.spoil(&real[which])
                    }
                };
                stranger.send(&packet);
            }
            frame(host);
            25
        };
        thrown += throw(&stranger, &mut host, &real, &mut dice);

        stranger.send(&real[0]);
        stranger.is_answered(&mut host);
        real.push(next_packet(&mut stranger.speaker));
        thrown += throw(&stranger, &mut host, &real, &mut dice);

        stranger.connect(&mut host);
        for inner in real_packets(&config, &mut dice) {
            let inner = match dice.below(4) {
                0 => inner,
                _ => dice.spoil(&inner),
            };
            // Sealed as it should be, so that the Host opens it and reads what is inside.
            if let Ok((_, packet)) = stranger.speaker.generate_payload_packet(&inner) {
                real.push(packet.to_vec());
                stranger.send(real.last().unwrap());
                thrown += 1;
            }
        }
        frame(&mut host);
        real.push(next_packet(&mut stranger.speaker));
        real.push(stranger.speaker.disconnect().unwrap().1.to_vec());
        thrown += throw(&stranger, &mut host, &real, &mut dice);
        stranger.send(real.last().unwrap());
        frame(&mut host);
    }
    assert!(thrown > 4000, "{thrown}");
    // Time for those who were left to be shown out.
    for _ in 0..(4.0 * FPS) as usize {
        host.update();
    }
    a_friend_gets_in(&mut host);
}
