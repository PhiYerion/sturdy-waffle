use poker2::game::{self, Game, Player};

fn players_with_chips(chips: u32, count: u32) -> Vec<Player> {
    (0..count)
        .map(|id| Player {
            id,
            name: format!("P{id}").into(),
            chips,
        })
        .collect()
}

fn send(game: &mut Game, player_id: u32, seq: u64, action: game::interface::Action) {
    let msg = game::interface::Message {
        player_id,
        seq,
        action,
    };
    game.action(msg);
}

#[test]
fn mock_hand_progression_with_blinds() {
    let players = players_with_chips(100, 3);
    let mut game = Game::new([5u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;
    game.dealer_index = 0;

    send(&mut game, 0, 0, game::interface::Action::Seed([1u8; 32]));
    let hand = game.hand.as_ref().expect("hand should be active");

    assert_eq!(hand.active_player_id(), Some(0));
    assert_eq!(hand.river_cards().len(), 0);
    assert_eq!(hand.player_hand_info(0).unwrap().bet, 0);
    assert_eq!(hand.player_hand_info(1).unwrap().bet, 1);
    assert_eq!(hand.player_hand_info(2).unwrap().bet, 2);

    send(&mut game, 0, 1, game::interface::Action::Call);
    send(&mut game, 1, 2, game::interface::Action::Call);
    send(&mut game, 2, 3, game::interface::Action::Check);

    let hand = game.hand.as_ref().expect("hand should still be active");
    assert_eq!(hand.river_cards().len(), 3);
    assert_eq!(hand.active_player_id(), Some(1));
    for id in 0..3 {
        let info = hand.player_hand_info(id).unwrap();
        assert_eq!(info.bet, 0);
        assert_eq!(info.chips, 98);
    }
}

#[test]
fn heads_up_button_and_action_order() {
    let players = players_with_chips(100, 2);
    let mut game = Game::new([9u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;
    game.dealer_index = 0;

    send(&mut game, 0, 0, game::interface::Action::Seed([2u8; 32]));
    let hand = game.hand.as_ref().expect("hand should be active");

    assert_eq!(hand.active_player_id(), Some(0));
    assert_eq!(hand.player_hand_info(0).unwrap().bet, 1);
    assert_eq!(hand.player_hand_info(1).unwrap().bet, 2);

    send(&mut game, 0, 1, game::interface::Action::Call);
    send(&mut game, 1, 2, game::interface::Action::Check);

    let hand = game.hand.as_ref().expect("hand should still be active");
    assert_eq!(hand.river_cards().len(), 3);
    assert_eq!(hand.active_player_id(), Some(1));
}

#[test]
fn folding_ends_hand_and_awards_pot() {
    let players = players_with_chips(100, 2);
    let mut game = Game::new([3u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;
    game.dealer_index = 0;

    send(&mut game, 0, 0, game::interface::Action::Seed([4u8; 32]));
    send(&mut game, 0, 1, game::interface::Action::Fold);

    assert!(game.hand.is_none());
    assert_eq!(game.players[0].chips, 99);
    assert_eq!(game.players[1].chips, 101);
}
