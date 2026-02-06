use poker2::game::{self, Game, Player};
use poker2::game::{Card, Rank, Suit};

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
fn full_game_runs_to_completion() {
    let players = players_with_chips(100, 3);
    let total_chips: u32 = players.iter().map(|p| p.chips).sum();
    let mut game = Game::new([21u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;
    game.dealer_index = 0;

    send(&mut game, 0, 0, game::interface::Action::Seed([1u8; 32]));

    let mut seq = 1u64;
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
    let final_total: u32 = game.players.iter().map(|p| p.chips).sum();
    assert_eq!(final_total, total_chips);
}

#[test]
fn full_game_side_pot_distribution() {
    let players = players_with_chips(100, 3);
    let mut game = Game::new([22u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;
    game.dealer_index = 0;

    send(&mut game, 0, 0, game::interface::Action::Seed([2u8; 32]));
    {
        let hand = game.hand.as_mut().unwrap();
        hand.test_force_showdown(
            [
                Card { rank: Rank::Two, suit: Suit::Hearts },
                Card { rank: Rank::Three, suit: Suit::Spades },
                Card { rank: Rank::Four, suit: Suit::Diamonds },
                Card { rank: Rank::Five, suit: Suit::Clubs },
                Card { rank: Rank::Nine, suit: Suit::Hearts },
            ],
            &[
                (0, [Card { rank: Rank::King, suit: Suit::Hearts }, Card { rank: Rank::Queen, suit: Suit::Clubs }]),
                (1, [Card { rank: Rank::Nine, suit: Suit::Spades }, Card { rank: Rank::Nine, suit: Suit::Diamonds }]),
                (2, [Card { rank: Rank::Ace, suit: Suit::Hearts }, Card { rank: Rank::King, suit: Suit::Spades }]),
            ],
            vec![5, 3, 1],
            9,
            &[],
            &[(0, 95), (1, 97), (2, 99)],
        );
    }

    let active_id = game.hand.as_ref().unwrap().active_player_id().unwrap();
    send(&mut game, active_id, 1, game::interface::Action::Check);

    assert!(game.hand.is_none());
    assert_eq!(game.players[0].chips, 97);
    assert_eq!(game.players[1].chips, 101);
    assert_eq!(game.players[2].chips, 102);
}

#[test]
fn full_game_tie_split_remainder_policy() {
    let players = players_with_chips(100, 3);
    let mut game = Game::new([23u8; 32], players);
    game.small_blind = 1;
    game.big_blind = 2;
    game.ante = 0;
    game.dealer_index = 0;

    send(&mut game, 0, 0, game::interface::Action::Seed([3u8; 32]));
    {
        let hand = game.hand.as_mut().unwrap();
        hand.test_force_showdown(
            [
                Card { rank: Rank::Ace, suit: Suit::Hearts },
                Card { rank: Rank::Ace, suit: Suit::Spades },
                Card { rank: Rank::King, suit: Suit::Clubs },
                Card { rank: Rank::Queen, suit: Suit::Diamonds },
                Card { rank: Rank::Two, suit: Suit::Hearts },
            ],
            &[
                (0, [Card { rank: Rank::Ace, suit: Suit::Diamonds }, Card { rank: Rank::Three, suit: Suit::Clubs }]),
                (1, [Card { rank: Rank::Ace, suit: Suit::Clubs }, Card { rank: Rank::Four, suit: Suit::Spades }]),
                (2, [Card { rank: Rank::King, suit: Suit::Spades }, Card { rank: Rank::Jack, suit: Suit::Hearts }]),
            ],
            vec![1, 1, 1],
            3,
            &[],
            &[(0, 99), (1, 99), (2, 99)],
        );
    }

    let active_id = game.hand.as_ref().unwrap().active_player_id().unwrap();
    send(&mut game, active_id, 1, game::interface::Action::Check);

    assert!(game.hand.is_none());
    assert_eq!(game.players[0].chips, 101);
    assert_eq!(game.players[1].chips, 100);
    assert_eq!(game.players[2].chips, 99);
}
