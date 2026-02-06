use bevy_engine::prelude::*;
use bevy_engine::input::{ButtonState, keyboard::KeyboardInput};
use rand::RngCore;
use tracing::{debug, info, warn};

use crate::game::{Card, Game, Player, PlayerHandInfo, Rank, Suit, interface};
use crate::game::{best_rank, rank_label};
use crate::net::{NetAction, NetConfig, NetGame, NetPlugin, NetSession};
use crate::telemetry::init_tracing;

#[derive(Resource, Debug, Clone)]
pub struct BevyPokerConfig {
    pub room_url: String,
    pub local_player_id: u32,
    pub players: Vec<Player>,
    pub seed: [u8; 32],
    pub default_raise: u32,
}

#[derive(Resource, Debug)]
struct UiState {
    raise_amount: u32,
    raise_input: String,
    raise_input_focused: bool,
}

#[derive(Component)]
struct StatusText;

#[derive(Component)]
struct RootPanel;

#[derive(Component)]
struct LeftPanel;

#[derive(Component)]
struct RightPanel;

#[derive(Component)]
struct TablePanel;

#[derive(Component)]
struct SeatText {
    player_id: u32,
}

#[derive(Component)]
struct StatusStripText;

#[derive(Component)]
struct SeatContainer {
    player_id: u32,
}

#[derive(Component)]
struct SeatRing {
    player_id: u32,
}

#[derive(Component)]
struct SeatBetText {
    player_id: u32,
}

#[derive(Component)]
struct BoardText;

#[derive(Component)]
struct PotText;

#[derive(Component, Clone, Copy)]
enum ActionButtonKind {
    Seed,
    Fold,
    Raise,
    CallCheck,
}

#[derive(Component, Clone, Copy)]
struct RaiseAdjust(i32);

#[derive(Component)]
struct ActionButton;

#[derive(Component)]
struct RaiseAdjustButton;

#[derive(Component)]
struct QuickRaiseButton;

#[derive(Component)]
struct CallCheckText;

#[derive(Component)]
struct RaiseAmountText;

#[derive(Component)]
struct OpponentCardsText {
    player_id: u32,
}

#[derive(Component)]
struct YourCardsText;

#[derive(Component)]
struct HandRankText;

#[derive(Component)]
struct RaiseInputBox;

#[derive(Component)]
struct RaiseInputText;

#[derive(Component, Clone, Copy)]
enum QuickRaiseKind {
    HalfPot,
    Pot,
    AllIn,
}

pub struct BevyPokerPlugin;

impl Plugin for BevyPokerPlugin {
    fn build(&self, app: &mut App) {
        init_tracing();
        info!("bevy: initializing poker UI plugin");
        let config = app
            .world()
            .get_resource::<BevyPokerConfig>()
            .cloned()
            .unwrap_or_else(|| {
                panic!("BevyPokerConfig resource must be inserted before adding BevyPokerPlugin");
            });

        info!(
            room_url = %config.room_url,
            local_player_id = config.local_player_id,
            player_count = config.players.len(),
            "bevy: config loaded"
        );

        app.world_mut().insert_resource(NetConfig {
            room_url: config.room_url.clone(),
        });
        app.world_mut().insert_resource(config.clone());
        app.world_mut().insert_resource(NetGame {
            game: Game::new(config.seed, config.players.clone()),
            local_player_id: config.local_player_id,
            next_seq: 0,
        });
        app.world_mut().insert_resource(UiState {
            raise_amount: config.default_raise.max(1),
            raise_input: config.default_raise.max(1).to_string(),
            raise_input_focused: false,
        });

        app.add_plugins(NetPlugin)
            .add_systems(Startup, setup_ui_system)
            .add_systems(
                Update,
                (
                    button_system,
                    raise_input_system,
                    update_status_system,
                    update_seat_system,
                    update_board_system,
                    update_action_bar_system,
                    update_raise_input_text_system,
                    update_turn_emphasis_system,
                    update_hand_reveal_system,
                    update_status_strip_system,
                ),
            );
    }
}

fn setup_ui_system(mut commands: Commands, config: Res<BevyPokerConfig>) {
    info!("bevy: setting up UI");
    commands.spawn(Camera2d);

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                ..default()
            },
            BackgroundColor(Color::srgb(0.07, 0.09, 0.11)),
            RootPanel,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Percent(65.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.10, 0.12, 0.14)),
                LeftPanel,
            ))
            .with_children(|left| {
                left.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(28.0),
                        padding: UiRect::horizontal(Val::Px(10.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.12, 0.16, 0.18)),
                ))
                .with_children(|strip| {
                    strip.spawn((
                        Text::new("Blinds: -  Ante: -  Street: -  To call: -"),
                        TextFont {
                            font_size: 14.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.92, 0.95, 0.98)),
                        StatusStripText,
                    ));
                });

                left.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(70.0),
                        position_type: PositionType::Relative,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.06, 0.18, 0.10)),
                    TablePanel,
                ))
                .with_children(|table| {
                    table
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                position_type: PositionType::Absolute,
                                left: Val::Percent(0.0),
                                top: Val::Percent(0.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                        ))
                        .with_children(|center| {
                            center
                                .spawn(Node {
                                    width: Val::Percent(60.0),
                                    padding: UiRect::all(Val::Px(10.0)),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(6.0),
                                    ..default()
                                })
                                .with_children(|col| {
                                    col.spawn((
                                        Text::new("Pot: -"),
                                        TextFont {
                                            font_size: 18.0,
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.95, 0.97, 1.0)),
                                        PotText,
                                    ));
                                    col.spawn((
                                        Text::new("Board: -"),
                                        TextFont {
                                            font_size: 18.0,
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.95, 0.97, 1.0)),
                                        BoardText,
                                    ));
                                });
                        });

                    let seat_count = config.players.len().max(1);
                    for (idx, player) in config.players.iter().enumerate() {
                        let angle = (idx as f32) / (seat_count as f32) * std::f32::consts::TAU
                            - std::f32::consts::FRAC_PI_2;
                        let radius = 40.0;
                        let x = 50.0 + radius * angle.cos();
                        let y = 50.0 + radius * angle.sin();
                        table
                            .spawn((
                                Node {
                                    width: Val::Px(160.0),
                                    height: Val::Px(64.0),
                                    position_type: PositionType::Absolute,
                                    left: Val::Percent(x),
                                    top: Val::Percent(y),
                                    padding: UiRect::all(Val::Px(6.0)),
                                    border: UiRect::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.12, 0.14, 0.16)),
                                BorderColor::all(Color::NONE),
                                SeatContainer { player_id: player.id },
                            ))
                            .with_children(|seat| {
                                seat.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(0.0),
                                        top: Val::Px(0.0),
                                        width: Val::Percent(100.0),
                                        height: Val::Percent(100.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(Color::NONE),
                                    SeatRing { player_id: player.id },
                                ));
                                seat.spawn((
                                    Text::new(format!("{} (id {})", player.name, player.id)),
                                    TextFont {
                                        font_size: 14.0,
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.92, 0.94, 0.97)),
                                    SeatText { player_id: player.id },
                                ));
                                seat.spawn((
                                    Text::new("Bet: -"),
                                    TextFont {
                                        font_size: 12.0,
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.8, 0.83, 0.88)),
                                    SeatBetText { player_id: player.id },
                                ));
                                if player.id != config.local_player_id {
                                    seat.spawn((
                                        Text::new("Cards: ??"),
                                        TextFont {
                                            font_size: 12.0,
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.75, 0.78, 0.82)),
                                        OpponentCardsText { player_id: player.id },
                                    ));
                                }
                            });
                    }
                });

                left.spawn((
                    Text::new("Loading..."),
                    TextFont {
                        font_size: 18.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.90, 0.92, 0.95)),
                    StatusText,
                ));
            });

            root.spawn((
                Node {
                    width: Val::Percent(35.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.12, 0.14, 0.16)),
                RightPanel,
            ))
            .with_children(|right| {
                right.spawn((
                    Text::new("Your cards: -"),
                    TextFont {
                        font_size: 20.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.98, 0.99, 1.0)),
                    YourCardsText,
                ));
                right.spawn((
                    Text::new("Hand: -"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.85, 0.88, 0.92)),
                    HandRankText,
                ));

                right.spawn((
                    Text::new("Actions"),
                    TextFont {
                        font_size: 22.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.95, 0.97, 1.0)),
                ));

                right
                    .spawn(Node {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_call_check_button(row);
                        spawn_action_button(row, "Fold", ActionButtonKind::Fold);
                        spawn_action_button(row, "Raise", ActionButtonKind::Raise);
                    });

                right.spawn((
                    Text::new("Raise"),
                    TextFont {
                        font_size: 16.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.8, 0.83, 0.88)),
                ));

                right
                    .spawn(Node {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                width: Val::Px(120.0),
                                height: Val::Px(28.0),
                                padding: UiRect::horizontal(Val::Px(6.0)),
                                justify_content: JustifyContent::FlexStart,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.10, 0.12, 0.16)),
                            BorderColor::all(Color::srgb(0.3, 0.34, 0.40)),
                            RaiseInputBox,
                        ))
                        .with_children(|input| {
                            input.spawn((
                                Text::new(""),
                                TextFont {
                                    font_size: 16.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.9, 0.92, 0.96)),
                                RaiseInputText,
                            ));
                        });
                        row.spawn((
                            Text::new("Raise"),
                            TextFont {
                                font_size: 14.0,
                                ..default()
                            },
                            TextColor(Color::srgb(0.8, 0.83, 0.88)),
                        ));
                        spawn_raise_adjust_button(row, "-10", RaiseAdjust(-10));
                        spawn_raise_adjust_button(row, "-1", RaiseAdjust(-1));
                        spawn_raise_adjust_button(row, "+1", RaiseAdjust(1));
                        spawn_raise_adjust_button(row, "+10", RaiseAdjust(10));
                    });

                right.spawn((
                    Text::new("Quick"),
                    TextFont {
                        font_size: 16.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.8, 0.83, 0.88)),
                ));

                right
                    .spawn(Node {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_quick_raise_button(row, "1/2 Pot", QuickRaiseKind::HalfPot);
                        spawn_quick_raise_button(row, "Pot", QuickRaiseKind::Pot);
                        spawn_quick_raise_button(row, "All-in", QuickRaiseKind::AllIn);
                    });

                right.spawn((
                    Text::new("Host"),
                    TextFont {
                        font_size: 16.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.8, 0.83, 0.88)),
                ));

                spawn_action_button(right, "Seed", ActionButtonKind::Seed);
            });
        });
}

fn spawn_action_button(parent: &mut ChildSpawnerCommands, label: &str, kind: ActionButtonKind) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(36.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.18, 0.20, 0.24)),
            kind,
            ActionButton,
        ))
        .with_child((
            Text::new(label),
            TextFont {
                font_size: 16.0,
                ..default()
            },
            TextColor(Color::srgb(0.95, 0.97, 1.0)),
        ));
}

fn spawn_call_check_button(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(36.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.18, 0.20, 0.24)),
            ActionButtonKind::CallCheck,
            ActionButton,
        ))
        .with_child((
            Text::new("Call/Check"),
            TextFont {
                font_size: 16.0,
                ..default()
            },
            TextColor(Color::srgb(0.95, 0.97, 1.0)),
            CallCheckText,
        ));
}

fn spawn_quick_raise_button(parent: &mut ChildSpawnerCommands, label: &str, kind: QuickRaiseKind) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Px(86.0),
                height: Val::Px(32.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.16, 0.18, 0.22)),
            QuickRaiseButton,
            kind,
        ))
        .with_child((
            Text::new(label),
            TextFont {
                font_size: 14.0,
                ..default()
            },
            TextColor(Color::srgb(0.9, 0.92, 0.96)),
        ));
}

fn spawn_raise_adjust_button(parent: &mut ChildSpawnerCommands, label: &str, adjust: RaiseAdjust) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Px(48.0),
                height: Val::Px(32.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.16, 0.18, 0.22)),
            adjust,
            RaiseAdjustButton,
        ))
        .with_child((
            Text::new(label),
            TextFont {
                font_size: 14.0,
                ..default()
            },
            TextColor(Color::srgb(0.9, 0.92, 0.96)),
        ));
}

fn button_system(
    mut interaction_query: Query<
        (&Interaction, &ActionButtonKind),
        (Changed<Interaction>, With<Button>),
    >,
    mut adjust_query: Query<(&Interaction, &RaiseAdjust), (Changed<Interaction>, With<Button>)>,
    mut quick_query: Query<(&Interaction, &QuickRaiseKind), (Changed<Interaction>, With<Button>)>,
    mut ui_state: ResMut<UiState>,
    mut actions: MessageWriter<NetAction>,
    session: Res<NetSession>,
    net_game: Res<NetGame>,
) {
    for (interaction, kind) in interaction_query.iter_mut() {
        if *interaction != Interaction::Pressed {
            continue;
        }

        let action = match kind {
            ActionButtonKind::Seed => {
                if !session.is_host {
                    warn!("bevy: seed ignored (not host)");
                    continue;
                }
                let mut seed = [0u8; 32];
                rand::rng().fill_bytes(&mut seed);
                debug!("bevy: seed action generated");
                interface::Action::Seed(seed)
            }
            ActionButtonKind::Fold => interface::Action::Fold,
            ActionButtonKind::Raise => {
                let parsed = ui_state
                    .raise_input
                    .parse::<u32>()
                    .ok()
                    .unwrap_or(ui_state.raise_amount);
                let amount = parsed.max(1);
                ui_state.raise_amount = amount;
                ui_state.raise_input = amount.to_string();
                interface::Action::Raise(amount)
            }
            ActionButtonKind::CallCheck => {
                let to_call = net_game
                    .game
                    .hand
                    .as_ref()
                    .and_then(|hand| hand.player_hand_info(net_game.local_player_id).map(|info| hand_to_call(hand, info.bet)))
                    .unwrap_or(0);
                if to_call > 0 {
                    interface::Action::Call
                } else {
                    interface::Action::Check
                }
            }
        };

        debug!(action = ?action, "bevy: action pressed");
        actions.write(NetAction(action));
    }

    for (interaction, adjust) in adjust_query.iter_mut() {
        if *interaction != Interaction::Pressed {
            continue;
        }

        let next = (ui_state.raise_amount as i32).saturating_add(adjust.0);
        let clamped = next.max(1) as u32;
        if clamped != ui_state.raise_amount {
            debug!(
                previous = ui_state.raise_amount,
                next = clamped,
                "bevy: raise amount adjusted"
            );
        }
        ui_state.raise_amount = clamped;
        if !ui_state.raise_input_focused {
            ui_state.raise_input = ui_state.raise_amount.to_string();
        }
    }

    for (interaction, kind) in quick_query.iter_mut() {
        if *interaction != Interaction::Pressed {
            continue;
        }

        let Some(hand) = net_game.game.hand.as_ref() else {
            continue;
        };
        let Some(info) = hand.player_hand_info(net_game.local_player_id) else {
            continue;
        };
        let to_call = hand_to_call(hand, info.bet);
        let pot = hand.pot();
        let target = match kind {
            QuickRaiseKind::HalfPot => (pot / 2).max(1),
            QuickRaiseKind::Pot => pot.max(1),
            QuickRaiseKind::AllIn => info.chips.saturating_sub(to_call).max(1),
        };
        ui_state.raise_amount = target;
        if !ui_state.raise_input_focused {
            ui_state.raise_input = ui_state.raise_amount.to_string();
        }
    }
}

fn raise_input_system(
    mut interactions: Query<&Interaction, (Changed<Interaction>, With<RaiseInputBox>)>,
    mut ui_state: ResMut<UiState>,
    mut key_evr: EventReader<KeyboardInput>,
) {
    for interaction in &mut interactions {
        if *interaction == Interaction::Pressed {
            ui_state.raise_input_focused = true;
        }
    }

    if !ui_state.raise_input_focused {
        return;
    }

    for ev in key_evr.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        if let Some(text) = &ev.text {
            for ch in text.chars() {
                if ch.is_ascii_digit() {
                    ui_state.raise_input.push(ch);
                }
            }
        }
        match ev.key_code {
            KeyCode::Backspace => {
                ui_state.raise_input.pop();
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape => {
                ui_state.raise_input_focused = false;
            }
            _ => {}
        }
    }
}

fn update_status_system(
    net_game: Res<NetGame>,
    ui_state: Res<UiState>,
    mut query: Query<&mut Text, With<StatusText>>,
) {
    if !net_game.is_changed() && !ui_state.is_changed() {
        return;
    }

    let Ok(mut text) = query.single_mut() else {
        warn!("bevy: status text entity missing");
        return;
    };

    let mut status = String::new();
    let player_count = net_game.game.players.len();
    let (dealer_idx, sb_idx, bb_idx) = if let Some(hand) = net_game.game.hand.as_ref() {
        positions(player_count, hand.dealer_index())
    } else {
        positions(player_count, net_game.game.dealer_index)
    };

    status.push_str("Table\n");
    status.push_str(&format!(
        "- Blinds: {}/{}  Ante: {}\n",
        net_game.game.small_blind,
        net_game.game.big_blind,
        net_game.game.ante
    ));

    if let Some(hand) = net_game.game.hand.as_ref() {
        status.push_str(&format!("- Pot: {}\n", hand.pot()));
        status.push_str(&format!("- Street: {}\n", hand.state_label()));
        status.push_str("- Board: ");
        let river = hand.river_cards();
        if river.is_empty() {
            status.push_str("-\n");
        } else {
            for (idx, card) in river.iter().enumerate() {
                if idx > 0 {
                    status.push(' ');
                }
                status.push_str(&format_card(*card));
            }
            status.push('\n');
        }
    } else {
        status.push_str("- Pot: -\n- Street: -\n- Board: -\n");
    }

    status.push_str("\nAction\n");
    if let Some(hand) = net_game.game.hand.as_ref() {
        let active_id = hand.active_player_id();
        if let Some(active_id) = active_id {
            if let Some(active_player) = net_game.game.players.iter().find(|p| p.id == active_id) {
                status.push_str(&format!("- On: {} (id {})\n", active_player.name, active_player.id));
            } else {
                status.push_str(&format!("- On: id {}\n", active_id));
            }
        } else {
            status.push_str("- On: unknown\n");
        }

        if let Some(info) = hand.player_hand_info(net_game.local_player_id) {
            let to_call = hand.current_bet().saturating_sub(info.bet);
            status.push_str(&format!("- To call: {}\n", to_call));
            status.push_str(&format!("- Min raise: {}\n", hand.min_raise()));
        }
    } else {
        status.push_str("- On: -\n- To call: -\n- Min raise: -\n");
    }

    status.push_str(&format!("\nRaise amount: {}\n", ui_state.raise_amount));

    status.push_str("\nYou\n");
    if let Some(hand) = net_game.game.hand.as_ref() {
        if let Some(info) = hand.player_hand_info(net_game.local_player_id) {
            status.push_str(&format!(
                "- Stack: {}  Bet: {}  {}\n",
                info.chips,
                info.bet,
                if info.folded { "folded" } else { "active" }
            ));
        }
        status.push_str("- Hand: ");
        match hand.player_cards(net_game.local_player_id) {
            Some(cards) => {
                status.push_str(&format!("{} {}", format_card(cards[0]), format_card(cards[1])));
            }
            None => status.push_str("Unknown"),
        }
        status.push('\n');
    } else {
        if let Some(player) = net_game.game.players.iter().find(|p| p.id == net_game.local_player_id) {
            status.push_str(&format!("- Stack: {}\n", player.chips));
        } else {
            status.push_str("- Stack: -\n");
        }
        status.push_str("- Hand: -\n");
    }

    status.push_str("\nPlayers\n");
    for (idx, player) in net_game.game.players.iter().enumerate() {
        let mut tags = Vec::new();
        if idx == dealer_idx {
            tags.push("D");
        }
        if idx == sb_idx {
            tags.push("SB");
        }
        if idx == bb_idx {
            tags.push("BB");
        }
        if player.id == net_game.local_player_id {
            tags.push("You");
        }
        if let Some(hand) = net_game.game.hand.as_ref() {
            match hand.player_hand_info(player.id) {
                Some(PlayerHandInfo { chips, bet, folded, .. }) => {
                    status.push_str(&format!(
                        "- {} (id {}){}: {} chips, bet {}, {}\n",
                        player.name,
                        player.id,
                        if tags.is_empty() { "".to_string() } else { format!(" [{}]", tags.join(",")) },
                        chips,
                        bet,
                        if folded { "folded" } else { "active" }
                    ));
                }
                None => {
                    status.push_str(&format!(
                        "- {} (id {}){}: {} chips, bet -, unknown\n",
                        player.name,
                        player.id,
                        if tags.is_empty() { "".to_string() } else { format!(" [{}]", tags.join(",")) },
                        player.chips
                    ));
                }
            }
        } else {
            status.push_str(&format!(
                "- {} (id {}){}: {} chips\n",
                player.name,
                player.id,
                if tags.is_empty() { "".to_string() } else { format!(" [{}]", tags.join(",")) },
                player.chips
            ));
        }
    }

    debug!(
        player_count = net_game.game.players.len(),
        hand_active = net_game.game.hand.is_some(),
        "bevy: status updated"
    );
    text.0 = status;
}

fn update_action_bar_system(
    net_game: Res<NetGame>,
    ui_state: Res<UiState>,
    mut text_query: Query<(&mut Text, Option<&CallCheckText>)>,
) {
    if !net_game.is_changed() && !ui_state.is_changed() {
        return;
    }

    let mut label = "Check".to_string();
    if let Some(hand) = net_game.game.hand.as_ref() {
        if let Some(info) = hand.player_hand_info(net_game.local_player_id) {
            let to_call = hand_to_call(hand, info.bet);
            if to_call > 0 {
                label = format!("Call {}", to_call);
            }
        }
    } else {
        label = "Call/Check".to_string();
    }

    for (mut text, is_call) in &mut text_query {
        if is_call.is_some() {
            text.0 = label.clone();
        }
    }
}

fn update_raise_input_text_system(
    ui_state: Res<UiState>,
    mut text: Query<&mut Text, With<RaiseInputText>>,
) {
    if !ui_state.is_changed() {
        return;
    }
    let Ok(mut text) = text.single_mut() else {
        return;
    };
    if ui_state.raise_input.is_empty() {
        text.0 = "0".to_string();
    } else {
        text.0 = ui_state.raise_input.clone();
    }
}

fn update_seat_system(
    net_game: Res<NetGame>,
    mut seat_sets: ParamSet<(
        Query<(&SeatText, &mut Text)>,
        Query<(&SeatBetText, &mut Text)>,
    )>,
) {
    if !net_game.is_changed() {
        return;
    }

    let player_count = net_game.game.players.len();
    let dealer_index = if let Some(hand) = net_game.game.hand.as_ref() {
        hand.dealer_index()
    } else {
        net_game.game.dealer_index
    };
    let (dealer_idx, sb_idx, bb_idx) = positions(player_count, dealer_index);

    for (seat, mut text) in &mut seat_sets.p0() {
        let Some(player) = net_game.game.players.iter().find(|p| p.id == seat.player_id) else {
            continue;
        };

        let mut tags = Vec::new();
        if let Some(idx) = net_game.game.players.iter().position(|p| p.id == player.id) {
            if idx == dealer_idx {
                tags.push("D");
            }
            if idx == sb_idx {
                tags.push("SB");
            }
            if idx == bb_idx {
                tags.push("BB");
            }
        }
        if player.id == net_game.local_player_id {
            tags.push("You");
        }

        let tag_str = if tags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", tags.join(","))
        };

        if let Some(hand) = net_game.game.hand.as_ref() {
            if let Some(info) = hand.player_hand_info(player.id) {
                text.0 = format!(
                    "{}{}\nStack: {}  Bet: {}\n{}",
                    player.name,
                    tag_str,
                    info.chips,
                    info.bet,
                    if info.folded { "Folded" } else { "Active" }
                );
                continue;
            }
        }

        text.0 = format!("{}{}\nStack: {}", player.name, tag_str, player.chips);
    }

    for (bet, mut text) in &mut seat_sets.p1() {
        let Some(player) = net_game.game.players.iter().find(|p| p.id == bet.player_id) else {
            continue;
        };
        if let Some(hand) = net_game.game.hand.as_ref() {
            if let Some(info) = hand.player_hand_info(player.id) {
                if info.folded {
                    text.0 = "Bet: -".to_string();
                } else {
                    text.0 = format!("Bet: {}", info.bet);
                }
            } else {
                text.0 = "Bet: -".to_string();
            }
        } else {
            text.0 = "Bet: -".to_string();
        }
    }
}

fn update_board_system(
    net_game: Res<NetGame>,
    mut text_query: Query<(&mut Text, Option<&PotText>, Option<&BoardText>)>,
) {
    if !net_game.is_changed() {
        return;
    }

    let (mut pot_line, mut board_line) = if let Some(hand) = net_game.game.hand.as_ref() {
        let mut pot_line = format!("Pot: {}", hand.pot());
        let side_pots = hand.side_pots();
        if side_pots.len() > 1 {
            let mut parts = Vec::new();
            for (idx, amount) in side_pots.iter().enumerate() {
                if idx == 0 {
                    continue;
                }
                parts.push(format!("Side {}: {}", idx, amount));
            }
            if !parts.is_empty() {
                pot_line.push_str("  ");
                pot_line.push_str(&parts.join("  "));
            }
        }

        let river = hand.river_cards();
        let board_line = if river.is_empty() {
            "Board: -".to_string()
        } else {
            let mut line = String::from("Board: ");
            for (idx, card) in river.iter().enumerate() {
                if idx > 0 {
                    line.push(' ');
                }
                line.push_str(&format_card(*card));
            }
            line
        };

        (pot_line, board_line)
    } else {
        ("Pot: -".to_string(), "Board: -".to_string())
    };

    for (mut text, is_pot, is_board) in &mut text_query {
        if is_pot.is_some() {
            text.0 = pot_line.clone();
        } else if is_board.is_some() {
            text.0 = board_line.clone();
        }
    }
}

fn update_status_strip_system(
    net_game: Res<NetGame>,
    mut strip: Query<&mut Text, With<StatusStripText>>,
) {
    if !net_game.is_changed() {
        return;
    }

    let Ok(mut text) = strip.single_mut() else {
        return;
    };

    let blinds = format!("{}/{}", net_game.game.small_blind, net_game.game.big_blind);
    let ante = net_game.game.ante;

    if let Some(hand) = net_game.game.hand.as_ref() {
        let street = hand.state_label();
        let to_call = hand
            .player_hand_info(net_game.local_player_id)
            .map(|info| hand_to_call(hand, info.bet))
            .unwrap_or(0);
        text.0 = format!("Blinds: {blinds}  Ante: {ante}  Street: {street}  To call: {to_call}");
    } else {
        text.0 = format!("Blinds: {blinds}  Ante: {ante}  Street: -  To call: -");
    }
}

fn update_turn_emphasis_system(
    time: Res<Time>,
    net_game: Res<NetGame>,
    mut bg_sets: ParamSet<(
        Query<&mut BackgroundColor, (With<RootPanel>, Without<LeftPanel>, Without<RightPanel>)>,
        Query<&mut BackgroundColor, (With<LeftPanel>, Without<RightPanel>)>,
        Query<&mut BackgroundColor, With<RightPanel>>,
        Query<&mut BackgroundColor, (With<ActionButton>, Without<RaiseAdjustButton>, Without<QuickRaiseButton>)>,
        Query<&mut BackgroundColor, With<RaiseAdjustButton>>,
        Query<&mut BackgroundColor, With<QuickRaiseButton>>,
    )>,
    mut seat_rings: Query<(&SeatRing, &mut BorderColor)>,
) {
    let is_local_turn = net_game
        .game
        .hand
        .as_ref()
        .and_then(|hand| hand.active_player_id())
        .map(|id| id == net_game.local_player_id)
        .unwrap_or(false);

    let pulse = (time.elapsed_secs() * 6.0).sin() * 0.5 + 0.5;

    let (root_color, left_color, right_color) = if is_local_turn {
        (
            Color::srgb(0.18, 0.20, 0.23),
            Color::srgb(0.20, 0.22, 0.25),
            Color::srgb(0.22, 0.24, 0.27),
        )
    } else {
        (
            Color::srgb(0.07, 0.09, 0.11),
            Color::srgb(0.10, 0.12, 0.14),
            Color::srgb(0.12, 0.14, 0.16),
        )
    };

    if let Some(mut bg) = bg_sets.p0().iter_mut().next() {
        bg.0 = root_color;
    }
    if let Some(mut bg) = bg_sets.p1().iter_mut().next() {
        bg.0 = left_color;
    }
    if let Some(mut bg) = bg_sets.p2().iter_mut().next() {
        bg.0 = right_color;
    }

    let base_action = (0.18, 0.20, 0.24);
    let base_adjust = (0.16, 0.18, 0.22);
    let base_quick = (0.16, 0.18, 0.22);
    let boost = if is_local_turn { 0.10 * pulse } else { 0.0 };

    let action_color = Color::srgb(
        (base_action.0 + boost).min(1.0),
        (base_action.1 + boost).min(1.0),
        (base_action.2 + boost).min(1.0),
    );
    let adjust_color = Color::srgb(
        (base_adjust.0 + boost).min(1.0),
        (base_adjust.1 + boost).min(1.0),
        (base_adjust.2 + boost).min(1.0),
    );
    let quick_color = Color::srgb(
        (base_quick.0 + boost).min(1.0),
        (base_quick.1 + boost).min(1.0),
        (base_quick.2 + boost).min(1.0),
    );

    for mut bg in &mut bg_sets.p3() {
        bg.0 = action_color;
    }
    for mut bg in &mut bg_sets.p4() {
        bg.0 = adjust_color;
    }
    for mut bg in &mut bg_sets.p5() {
        bg.0 = quick_color;
    }

    let active_id = net_game
        .game
        .hand
        .as_ref()
        .and_then(|hand| hand.active_player_id());
    for (ring, mut border) in &mut seat_rings {
        if Some(ring.player_id) == active_id {
            let ring_boost = 0.35 + 0.35 * pulse;
            border.top = Color::srgb(0.2 + ring_boost, 0.6 + ring_boost * 0.3, 0.3 + ring_boost * 0.2);
            border.right = border.top;
            border.bottom = border.top;
            border.left = border.top;
        } else {
            border.top = Color::NONE;
            border.right = Color::NONE;
            border.bottom = Color::NONE;
            border.left = Color::NONE;
        }
    }
}

fn update_hand_reveal_system(
    net_game: Res<NetGame>,
    mut text_query: Query<(
        &mut Text,
        Option<&YourCardsText>,
        Option<&HandRankText>,
        Option<&OpponentCardsText>,
    )>,
) {
    if !net_game.is_changed() {
        return;
    }

    if let Some(hand) = net_game.game.hand.as_ref() {
        let your_cards_str = hand
            .player_cards(net_game.local_player_id)
            .map(|cards| format!("{} {}", format_card(cards[0]), format_card(cards[1])))
            .unwrap_or_else(|| "-".to_string());
        let your_line = format!("Your cards: {}", your_cards_str);
        let mut rank_line = "Hand: -".to_string();

        if hand.state_label() == "River" {
            if let Some(cards) = hand.player_cards(net_game.local_player_id) {
                let rank = best_rank(hand.river_cards(), &cards);
                rank_line = format!("Hand: {}", rank_label(rank));
            } else {
                rank_line = "Hand: -".to_string();
            }
        }

        for (mut text, is_your, is_rank, opp) in &mut text_query {
            if is_your.is_some() {
                text.0 = your_line.clone();
            } else if is_rank.is_some() {
                text.0 = rank_line.clone();
            } else if let Some(opp) = opp {
                if hand.state_label() == "River" {
                    if let Some(cards) = hand.player_cards(opp.player_id) {
                        text.0 = format!(
                            "Cards: {} {}",
                            format_card(cards[0]),
                            format_card(cards[1])
                        );
                    } else {
                        text.0 = "Cards: ??".to_string();
                    }
                } else {
                    text.0 = "Cards: ??".to_string();
                }
            }
        }
    } else {
        for (mut text, is_your, is_rank, opp) in &mut text_query {
            if is_your.is_some() {
                text.0 = "Your cards: -".to_string();
            } else if is_rank.is_some() {
                text.0 = "Hand: -".to_string();
            } else if opp.is_some() {
                text.0 = "Cards: ??".to_string();
            }
        }
    }
}

fn hand_to_call(hand: &crate::game::Hand, bet: u32) -> u32 {
    hand.current_bet().saturating_sub(bet)
}

fn positions(player_count: usize, dealer_index: usize) -> (usize, usize, usize) {
    if player_count == 0 {
        return (0, 0, 0);
    }
    let dealer = dealer_index % player_count;
    if player_count == 1 {
        return (dealer, dealer, dealer);
    }
    if player_count == 2 {
        let sb = dealer;
        let bb = (dealer + 1) % player_count;
        return (dealer, sb, bb);
    }
    let sb = (dealer + 1) % player_count;
    let bb = (dealer + 2) % player_count;
    (dealer, sb, bb)
}

fn format_card(card: Card) -> String {
    let rank = match card.rank {
        Rank::Two => "2",
        Rank::Three => "3",
        Rank::Four => "4",
        Rank::Five => "5",
        Rank::Six => "6",
        Rank::Seven => "7",
        Rank::Eight => "8",
        Rank::Nine => "9",
        Rank::Ten => "T",
        Rank::Jack => "J",
        Rank::Queen => "Q",
        Rank::King => "K",
        Rank::Ace => "A",
    };

    let suit = match card.suit {
        Suit::Hearts => "H",
        Suit::Diamonds => "D",
        Suit::Clubs => "C",
        Suit::Spades => "S",
    };

    format!("{rank}{suit}")
}
