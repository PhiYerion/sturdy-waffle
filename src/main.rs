pub mod game;
pub mod net;
pub mod bevy;
pub mod telemetry;

use bevy_engine::prelude::*;
use rand::RngCore;
use crate::bevy::{BevyPokerConfig, BevyPokerPlugin};
use crate::game::Player;
use crate::telemetry::init_tracing;

fn main() {
    init_tracing();

    let mut seed = [0u8; 32];
    rand::rng().fill_bytes(&mut seed);

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(BevyPokerConfig {
            room_url: "ws://127.0.0.1:3536/poker".to_string(),
            local_player_id: 0,
            players: vec![
                Player {
                    id: 0,
                    name: "Player 1".into(),
                    chips: 1_000,
                },
                Player {
                    id: 1,
                    name: "Player 2".into(),
                    chips: 1_000,
                },
            ],
            seed,
            default_raise: 20,
        })
        .add_plugins(BevyPokerPlugin)
        .run();
}
