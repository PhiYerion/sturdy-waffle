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
fn total_chips_conserved_across_multiple_hands() {
    let players = players_with_chips(200, 3);
    let total_start: u32 = players.iter().map(|p| p.chips).sum();
    let mut game = Game::new([31u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;

    for hand_idx in 0..5u8 {
        send(&mut game, 0, (hand_idx as u64) * 100, game::interface::Action::Seed([hand_idx; 32]));
        let mut seq = (hand_idx as u64) * 100 + 1;
        let mut steps = 0u32;
        while game.hand.is_some() && steps < 200 {
            let hand = game.hand.as_ref().unwrap();
            let active_id = hand.active_player_id().unwrap();
            let info = hand.player_hand_info(active_id).unwrap();
            let to_call = hand.current_bet().saturating_sub(info.bet);
            let action = if to_call > 0 {
                game::interface::Action::Call
            } else {
                game::interface::Action::Check
            };
            send(&mut game, active_id, seq, action);
            seq += 1;
            steps += 1;
        }
        assert!(game.hand.is_none());
        let total_now: u32 = game.players.iter().map(|p| p.chips).sum();
        assert_eq!(total_now, total_start);
    }
}

#[test]
fn seed_is_ignored_while_hand_active() {
    let players = players_with_chips(100, 2);
    let mut game = Game::new([41u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;

    send(&mut game, 0, 0, game::interface::Action::Seed([1u8; 32]));
    assert!(game.hand.is_some());
    let pot_before = game.hand.as_ref().unwrap().pot();

    send(&mut game, 0, 1, game::interface::Action::Seed([2u8; 32]));
    assert!(game.hand.is_some());
    let pot_after = game.hand.as_ref().unwrap().pot();
    assert_eq!(pot_before, pot_after);
}
