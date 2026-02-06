use bevy_engine::prelude::*;
use bevy_matchbox::prelude::*;
use tracing::{debug, info, warn};

use crate::game::{Game, interface};
use crate::telemetry::init_tracing;

const RELIABLE_CHANNEL: usize = 0;

#[derive(Resource, Debug, Clone)]
pub struct NetConfig {
    pub room_url: String,
}

#[derive(Resource, Debug, Default, Clone)]
pub struct NetSession {
    pub local_peer_id: Option<PeerId>,
    pub is_host: bool,
    pub local_player_id: Option<u32>,
}

#[derive(Resource)]
pub struct NetGame {
    pub game: Game,
    pub local_player_id: u32,
    pub next_seq: u64,
}

#[derive(Message, Debug, Clone)]
pub struct NetAction(pub interface::Action);

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        init_tracing();
        app.init_resource::<NetSession>();
        app.add_message::<NetAction>()
            .add_systems(Startup, open_socket_system)
            .add_systems(Update, net_io_system);
    }
}

fn open_socket_system(
    mut commands: Commands,
    config: Res<NetConfig>,
    socket: Option<Res<MatchboxSocket>>,
) {
    if socket.is_some() {
        debug!("net: socket already open");
        return;
    }

    let builder =
        WebRtcSocketBuilder::new(config.room_url.clone()).add_channel(ChannelConfig::reliable());
    info!(room_url = %config.room_url, "net: opening socket");
    commands.open_socket(builder);
}

fn net_io_system(
    mut socket: ResMut<MatchboxSocket>,
    mut actions: MessageReader<NetAction>,
    mut net_game: ResMut<NetGame>,
    mut session: ResMut<NetSession>,
) {
    socket.update_peers();

    let peers: Vec<_> = socket.connected_peers().collect();
    session.local_peer_id = socket.id();
    session.is_host = is_host(session.local_peer_id, &peers);
    session.local_player_id = compute_local_player_id(session.local_peer_id, &peers);
    if let Some(local_player_id) = session.local_player_id {
        if net_game.local_player_id != local_player_id {
            info!(
                previous = net_game.local_player_id,
                next = local_player_id,
                "net: local player id updated"
            );
            net_game.local_player_id = local_player_id;
        }
    }
    debug!(
        local_peer_id = ?session.local_peer_id,
        is_host = session.is_host,
        peer_count = peers.len(),
        local_player_id = session.local_player_id,
        "net: session updated"
    );
    if peers.is_empty() {
        debug!("net: no peers connected");
    } else {
        debug!(peer_count = peers.len(), "net: peers connected");
    }
    let channel = socket.channel_mut(RELIABLE_CHANNEL);

    for NetAction(action) in actions.read() {
        let msg = interface::Message {
            player_id: net_game.local_player_id,
            seq: net_game.next_seq,
            action: *action,
        };
        net_game.next_seq = net_game.next_seq.saturating_add(1);

        net_game.game.action(msg.clone());

        let packet = encode_message(&msg);
        for peer in &peers {
            channel.send(packet.clone(), *peer);
        }
        debug!(seq = msg.seq, player_id = msg.player_id, "net: sent action");
    }

    for (_peer, packet) in channel.receive() {
        match decode_message(&packet) {
            Some(msg) => {
                debug!(
                    seq = msg.seq,
                    player_id = msg.player_id,
                    "net: received action"
                );
                net_game.game.action(msg)
            }
            None => warn!("net: dropped malformed packet"),
        }
    }
}

fn is_host(local_id: Option<PeerId>, peers: &[PeerId]) -> bool {
    let Some(local_id) = local_id else {
        return false;
    };
    let mut min_id = local_id;
    for peer in peers {
        if *peer < min_id {
            min_id = *peer;
        }
    }
    local_id == min_id
}

fn compute_local_player_id(local_id: Option<PeerId>, peers: &[PeerId]) -> Option<u32> {
    let local_id = local_id?;
    let mut ids = Vec::with_capacity(peers.len() + 1);
    ids.push(local_id);
    ids.extend(peers.iter().copied());
    ids.sort();
    ids.dedup();
    ids.iter()
        .position(|id| *id == local_id)
        .map(|idx| idx as u32)
}

fn encode_message(msg: &interface::Message) -> Box<[u8]> {
    let mut buf = Vec::with_capacity(4 + 8 + 1 + 32);
    buf.extend_from_slice(&msg.player_id.to_le_bytes());
    buf.extend_from_slice(&msg.seq.to_le_bytes());

    match &msg.action {
        interface::Action::Seed(seed) => {
            buf.push(0);
            buf.extend_from_slice(seed);
        }
        interface::Action::Check => buf.push(1),
        interface::Action::Call => buf.push(2),
        interface::Action::Fold => buf.push(3),
        interface::Action::Raise(amount) => {
            buf.push(4);
            buf.extend_from_slice(&amount.to_le_bytes());
        }
    }

    buf.into_boxed_slice()
}

fn decode_message(packet: &[u8]) -> Option<interface::Message> {
    if packet.len() < 13 {
        warn!(len = packet.len(), "net: packet too short");
        return None;
    }

    let player_id = u32::from_le_bytes(packet.get(0..4)?.try_into().ok()?);
    let seq = u64::from_le_bytes(packet.get(4..12)?.try_into().ok()?);
    let tag = *packet.get(12)?;

    let action = match tag {
        0 => {
            let bytes = packet.get(13..45)?;
            let mut seed = [0u8; 32];
            seed.copy_from_slice(bytes);
            interface::Action::Seed(seed)
        }
        1 => interface::Action::Check,
        2 => interface::Action::Call,
        3 => interface::Action::Fold,
        4 => {
            let bytes = packet.get(13..17)?;
            let amount = u32::from_le_bytes(bytes.try_into().ok()?);
            interface::Action::Raise(amount)
        }
        _ => {
            warn!(tag, "net: unknown action tag");
            return None;
        }
    };

    Some(interface::Message {
        player_id,
        seq,
        action,
    })
}
