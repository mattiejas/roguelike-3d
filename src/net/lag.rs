//! A slow connection on purpose, to see how a shared Run copes: `--lag 150` holds back all
//! that this computer sends and all that it receives for 150 ms. Between it and any other
//! computer, that is 150 ms each way.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy_replicon::{bytes::Bytes, prelude::*};

/// Something sent or received: when to let it through, from or to which joiner if this is the
/// Host, its channel and what it says.
type Held = (f64, Option<Entity>, usize, Bytes);

#[derive(Resource, Default)]
pub struct Lag {
    pub seconds: f64,
    heard: VecDeque<Held>,
    said: VecDeque<Held>,
}

impl Lag {
    pub fn of(milliseconds: u32) -> Self {
        Self {
            seconds: milliseconds as f64 / 1000.0,
            ..default()
        }
    }

    pub fn clear(&mut self) {
        self.heard.clear();
        self.said.clear();
    }
}

/// Take out of `queue` what has waited long enough.
fn due(queue: &mut VecDeque<Held>, now: f64) -> impl Iterator<Item = Held> + '_ {
    let ready = queue.partition_point(|(when, ..)| *when <= now);
    queue.drain(..ready)
}

fn is_slow(lag: Res<Lag>) -> bool {
    lag.seconds > 0.0
}

fn hold_what_is_heard(
    time: Res<Time<Real>>,
    channels: Res<RepliconChannels>,
    mut lag: ResMut<Lag>,
    mut from_host: ResMut<ClientMessages>,
    mut from_joiners: ResMut<ServerMessages>,
    joiners: Query<(), With<ConnectedClient>>,
) {
    let now = time.elapsed_secs_f64();
    let later = now + lag.seconds;
    for channel in 0..channels.server_channels().len() {
        let heard = from_host.drain_received(channel);
        lag.heard
            .extend(heard.map(|message| (later, None, channel, message)));
    }
    for channel in 0..channels.client_channels().len() {
        let heard = from_joiners.drain_received(channel);
        lag.heard
            .extend(heard.map(|(joiner, message)| (later, Some(joiner), channel, message)));
    }
    for (_, joiner, channel, message) in due(&mut lag.heard, now) {
        match joiner {
            // Whoever left in the meantime has nothing more to say.
            Some(joiner) if joiners.contains(joiner) => {
                from_joiners.insert_received(joiner, channel, message);
            }
            Some(_) => {}
            None => from_host.insert_received(channel, message),
        }
    }
}

fn hold_what_is_said(
    time: Res<Time<Real>>,
    mut lag: ResMut<Lag>,
    mut to_host: ResMut<ClientMessages>,
    mut to_joiners: ResMut<ServerMessages>,
    joiners: Query<(), With<ConnectedClient>>,
) {
    let now = time.elapsed_secs_f64();
    let later = now + lag.seconds;
    let said = to_host.drain_sent();
    lag.said
        .extend(said.map(|(channel, message)| (later, None, channel, message)));
    let said = to_joiners.drain_sent();
    lag.said
        .extend(said.map(|(joiner, channel, message)| (later, Some(joiner), channel, message)));
    for (_, joiner, channel, message) in due(&mut lag.said, now) {
        match joiner {
            // Whoever left in the meantime doesn't get to hear it.
            Some(joiner) if joiners.contains(joiner) => to_joiners.send(joiner, channel, message),
            Some(_) => {}
            None => to_host.send(channel, message),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        PreUpdate,
        hold_what_is_heard
            .after(ClientSystems::ReceivePackets)
            .after(ServerSystems::ReceivePackets)
            .before(ClientSystems::Receive)
            .before(ServerSystems::Receive)
            .run_if(is_slow),
    )
    .add_systems(
        PostUpdate,
        hold_what_is_said
            .after(ClientSystems::Send)
            .after(ServerSystems::Send)
            .before(ClientSystems::SendPackets)
            .before(ServerSystems::SendPackets)
            .run_if(is_slow),
    );
}
