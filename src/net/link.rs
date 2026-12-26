//! The connection itself: a UDP socket on each computer, and noticing when the other end is
//! gone.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet::{
    RenetChannelsExt, RenetClient, RenetServer,
    netcode::{
        ClientAuthentication, NetcodeClientTransport, NetcodeDisconnectReason, NetcodeError,
        NetcodeErrorEvent, NetcodeServerTransport, NetcodeTransportError, ServerAuthentication,
        ServerConfig,
    },
    renet::ConnectionConfig,
};

use super::{
    DEFAULT_PORT, Ended, Ending, MAX_PLAYERS, Role,
    joining::{self, Welcomed},
    lag::Lag,
};
use crate::{
    demo::Options,
    flow::{Flow, GameState, Go},
};

/// Tells this game's packets from anything else that arrives. It is the same for every
/// version, so that another version gets as far as being told that it is one.
pub(super) const PROTOCOL: u64 = 0x524f_4755_4533_4421;
/// Connections the Host accepts beyond the players, to tell them why they can't come in.
const ROOM_AT_THE_DOOR: usize = 4;
/// A joiner who hears nothing from the Host for this long takes the connection for lost.
const QUIET: f32 = 6.0;
/// The most that a single frame adds to that.
const LONGEST_FRAME: f32 = 0.25;
/// A joiner pretends its clock is this far ahead. The Host goes by its own clock to refuse
/// connections that were asked for too long ago, which would keep out a joiner whose clock is
/// a few minutes behind.
const CLOCK_SLACK: Duration = Duration::from_secs(24 * 60 * 60);

/// On a joiner: seconds since the Host was last heard.
#[derive(Resource, Default)]
pub struct Silence(pub f32);

pub(super) fn clock() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn connection(channels: &RepliconChannels) -> ConnectionConfig {
    ConnectionConfig {
        server_channels_config: channels.server_configs(),
        client_channels_config: channels.client_configs(),
        ..default()
    }
}

fn host(
    port: u16,
    channels: &RepliconChannels,
) -> io::Result<(RenetServer, NetcodeServerTransport)> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
    let config = ServerConfig {
        current_time: clock(),
        max_clients: MAX_PLAYERS - 1 + ROOM_AT_THE_DOOR,
        protocol_id: PROTOCOL,
        public_addresses: vec![socket.local_addr()?],
        // The password is asked for in `joining`, where a wrong one can be answered.
        authentication: ServerAuthentication::Unsecure,
    };
    let transport = NetcodeServerTransport::new(config, socket)?;
    Ok((RenetServer::new(connection(channels)), transport))
}

/// The Host's address, from what was typed: a name or a number, with or without a port.
fn resolve(address: &str, port: u16) -> Option<SocketAddr> {
    // Windows takes no address at all for this computer.
    if address.is_empty() {
        return None;
    }
    let with_port = address.to_socket_addrs().ok();
    let found = with_port.or_else(|| (address, port).to_socket_addrs().ok())?;
    // The Host listens for IPv4 only.
    found.into_iter().find(SocketAddr::is_ipv4)
}

fn join(
    host: SocketAddr,
    channels: &RepliconChannels,
) -> Result<(RenetClient, NetcodeClientTransport), Box<dyn std::error::Error>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    let now = clock();
    let authentication = ClientAuthentication::Unsecure {
        protocol_id: PROTOCOL,
        // Only has to differ from the other joiners'.
        client_id: now.as_nanos() as u64 ^ (std::process::id() as u64) << 32,
        server_addr: host,
        user_data: None,
    };
    let transport = NetcodeClientTransport::new(now + CLOCK_SLACK, authentication, socket)?;
    Ok((RenetClient::new(connection(channels)), transport))
}

/// Start hosting or joining, as the command line asked.
fn open(
    mut commands: Commands,
    options: Res<Options>,
    role: Res<Role>,
    channels: Res<RepliconChannels>,
    mut ended: ResMut<Ended>,
    mut flow: Flow,
) {
    let port = options.port.unwrap_or(DEFAULT_PORT);
    let failed = match *role {
        Role::Solo => return,
        Role::Host => match host(port, &channels) {
            Ok((server, transport)) => {
                let port = transport.addresses().first().map_or(port, SocketAddr::port);
                let password = match options.password.is_empty() {
                    true => "without",
                    false => "with",
                };
                info!("Hosting a Run on UDP port {port}, {password} a password");
                commands.insert_resource(server);
                commands.insert_resource(transport);
                return;
            }
            Err(error) => {
                warn!("Could not host on UDP port {port}: {error}");
                Ending::CouldNotHost { port }
            }
        },
        Role::Joined => {
            let address = options.join.as_deref().unwrap_or_default();
            let joined = match resolve(address, port) {
                Some(host) => join(host, &channels).map(|joined| (host, joined)),
                None => Err("no such address".into()),
            };
            match joined {
                Ok((host, (client, transport))) => {
                    info!("Joining the Run at {host}");
                    commands.insert_resource(client);
                    commands.insert_resource(transport);
                    return;
                }
                Err(error) => {
                    warn!("Could not join {address}: {error}");
                    Ending::NobodyThere
                }
            }
        }
    };
    ended.0 = Some(failed);
    flow.go(Go::Title);
}

/// Back on the title, a shared Run is over for this computer. Say so to the other end right
/// away rather than leave it waiting, and play solo from here on.
fn leave(world: &mut World) {
    if *world.resource::<Role>() == Role::Solo {
        return;
    }
    if let Some(mut transport) = world.remove_resource::<NetcodeClientTransport>() {
        transport.disconnect();
    }
    world.remove_resource::<RenetClient>();
    let transport = world.remove_resource::<NetcodeServerTransport>();
    let server = world.remove_resource::<RenetServer>();
    if let (Some(mut transport), Some(mut server)) = (transport, server) {
        transport.disconnect_all(&mut server);
    }
    joining::forget(world);
    world.resource_mut::<Lag>().clear();
    *world.resource_mut::<Role>() = Role::Solo;
}

/// What to make of how a connection ended, for someone who was or wasn't yet let in.
fn ending(reason: Option<NetcodeDisconnectReason>, welcomed: bool) -> Option<Ending> {
    use NetcodeDisconnectReason::*;
    Some(match reason {
        Some(DisconnectedByClient) => return None,
        Some(DisconnectedByServer) if welcomed => Ending::HostLeft,
        Some(DisconnectedByServer) => Ending::TurnedAway,
        Some(ConnectionDenied) => Ending::Full,
        Some(ConnectionRequestTimedOut | ConnectionResponseTimedOut | ConnectTokenExpired) => {
            Ending::NobodyThere
        }
        Some(ConnectionTimedOut) | None => Ending::Lost,
    })
}

/// A joiner's connection is gone. Unless the Host said why before, work it out.
fn notice_the_end(
    transport: Option<Res<NetcodeClientTransport>>,
    welcomed: Option<Res<Welcomed>>,
    mut ended: ResMut<Ended>,
    mut flow: Flow,
) {
    // There is none yet when the game starts, which also counts as not being connected.
    let Some(transport) = transport else {
        return;
    };
    if ended.0.is_none() {
        ended.0 = ending(transport.disconnect_reason(), welcomed.is_some());
    }
    flow.go(Go::Title);
}

/// A joiner whose packets come back unopened knows at once that nobody is there. Only Windows
/// says so. Everywhere else, and for all other trouble, the silence tells.
fn hear_trouble(
    trouble: On<NetcodeErrorEvent>,
    role: Res<Role>,
    welcomed: Option<Res<Welcomed>>,
    mut ended: ResMut<Ended>,
    mut flow: Flow,
) {
    match &**trouble {
        NetcodeTransportError::IO(error)
            if error.kind() == io::ErrorKind::ConnectionReset && *role == Role::Joined =>
        {
            ended.0.get_or_insert(match welcomed {
                Some(_) => Ending::HostLeft,
                None => Ending::NobodyThere,
            });
            flow.go(Go::Title);
        }
        // Being disconnected is reported every frame until the connection is put away.
        NetcodeTransportError::Netcode(NetcodeError::Disconnected(_))
        | NetcodeTransportError::Renet(_) => {}
        other => debug!("Trouble on the network: {other}"),
    }
}

fn mind_the_silence(
    time: Res<Time<Real>>,
    connection: Res<State<ClientState>>,
    mut silence: ResMut<Silence>,
    mut ended: ResMut<Ended>,
    mut flow: Flow,
) {
    if **connection != ClientState::Connected {
        silence.0 = 0.0;
        return;
    }
    // One long frame of our own is no silence: whatever arrived in it is only being read now.
    silence.0 += time.delta_secs().min(LONGEST_FRAME);
    if silence.0 > QUIET {
        ended.0.get_or_insert(Ending::Lost);
        flow.go(Go::Title);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Silence>()
        .add_observer(hear_trouble)
        .add_systems(Startup, open)
        .add_systems(OnEnter(GameState::Title), leave)
        .add_systems(
            OnEnter(ClientState::Disconnected),
            notice_the_end.run_if(super::has_joined),
        )
        .add_systems(Update, mind_the_silence.run_if(super::has_joined));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_may_come_with_its_port_or_without() {
        let local = |port| Some(SocketAddr::from((Ipv4Addr::LOCALHOST, port)));
        assert_eq!(resolve("127.0.0.1", 4000), local(4000));
        assert_eq!(resolve("127.0.0.1:5000", 4000), local(5000));
        assert_eq!(resolve("localhost", 4000), local(4000));
        assert_eq!(resolve("", 4000), None);
        assert_eq!(resolve("not an address", 4000), None);
    }

    #[test]
    fn how_a_connection_ended_says_what_to_tell_the_player() {
        use NetcodeDisconnectReason::*;
        assert_eq!(
            ending(Some(DisconnectedByServer), true),
            Some(Ending::HostLeft)
        );
        assert_eq!(
            ending(Some(DisconnectedByServer), false),
            Some(Ending::TurnedAway)
        );
        assert_eq!(ending(Some(ConnectionTimedOut), true), Some(Ending::Lost));
        assert_eq!(
            ending(Some(ConnectionRequestTimedOut), false),
            Some(Ending::NobodyThere)
        );
        assert_eq!(ending(Some(ConnectionDenied), false), Some(Ending::Full));
        assert_eq!(ending(Some(DisconnectedByClient), true), None);
    }
}
