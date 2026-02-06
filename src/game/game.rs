use rand::{SeedableRng, rngs::SmallRng};
use tracing::{debug, info, warn};

use crate::game::{
    hand::{Hand, HandResult},
    interface,
};

#[derive(Debug, Clone)]
pub struct Player {
    pub id: u32,
    pub name: Box<str>,
    pub chips: u32,
}

pub struct Game {
    pub players: Vec<Player>,
    pub rng: SmallRng,
    pub hand: Option<Hand>,
    pub dealer_index: usize,
    pub small_blind: u32,
    pub big_blind: u32,
    pub ante: u32,
}

impl Game {
    pub fn new(seed: [u8; 32], players: impl IntoIterator<Item = Player>) -> Self {
        let players: Vec<Player> = players.into_iter().collect();
        info!(player_count = players.len(), "game: created");
        Self {
            players,
            rng: SmallRng::from_seed(seed),
            hand: None,
            dealer_index: 0,
            small_blind: 10,
            big_blind: 20,
            ante: 0,
        }
    }

    pub fn new_hand(&mut self) {
        info!("game: starting new hand");
        if self.players.is_empty() {
            warn!("game: cannot start hand (no players)");
            return;
        }
        let dealer_index = self.dealer_index % self.players.len();
        self.hand = Some(Hand::new(
            &mut self.rng,
            self.players.iter(),
            dealer_index,
            self.small_blind,
            self.big_blind,
            self.ante,
        ));
        if let Some(hand) = self.hand.as_ref() {
            let updates = Self::collect_chips_from_hand(hand, &self.players);
            self.apply_chip_updates(updates);
        }
        self.dealer_index = (dealer_index + 1) % self.players.len();
    }

    fn collect_chips_from_hand(hand: &Hand, players: &[Player]) -> Vec<(u32, u32)> {
        let mut updates = Vec::with_capacity(players.len());
        for player in players {
            if let Some(chips) = hand.player_chips(player.id) {
                updates.push((player.id, chips));
            }
        }
        updates
    }

    fn apply_chip_updates(&mut self, updates: Vec<(u32, u32)>) {
        for (player_id, chips) in updates {
            if let Some(player) = self.players.iter_mut().find(|p| p.id == player_id) {
                player.chips = chips;
            }
        }
    }

    pub fn action(&mut self, msg: interface::Message) {
        debug!(player_id = msg.player_id, seq = msg.seq, action = ?msg.action, "game: action received");
        match msg.action {
            interface::Action::Seed(seed) => {
                if self.hand.is_some() {
                    warn!("game: seed ignored (hand already active)");
                    return;
                }
                info!("game: seeding and starting new hand");
                self.rng = SmallRng::from_seed(seed);
                self.new_hand();
                return;
            }
            _ => {}
        }

        if let Some(hand) = self.hand.as_mut() {
            let result = hand.action(msg);
            let updates = Self::collect_chips_from_hand(hand, &self.players);
            self.apply_chip_updates(updates);
            match result {
                HandResult::Winner(winner_info) => {
                    let player = &mut self.players[winner_info.player_idx];
                    player.chips += winner_info.pot_won;
                    self.hand = None; // Hand ends
                    info!(
                        winner_idx = winner_info.player_idx,
                        pot_won = winner_info.pot_won,
                        "game: hand complete"
                    );
                }
                HandResult::Payouts(payouts) => {
                    for payout in payouts {
                        if let Some(player) = self.players.get_mut(payout.player_idx) {
                            player.chips += payout.amount;
                        }
                    }
                    self.hand = None; // Hand ends
                    info!(payouts = "multiple", "game: hand complete");
                }
                HandResult::Tie => {
                    warn!("game: hand ended in tie (unimplemented)");
                    unimplemented!("Handle tie scenario");
                }
                HandResult::Error(err) => {
                    warn!(error = ?err, "game: hand error");
                }
                HandResult::Continue => {}
            }
        } else {
            warn!("game: action ignored (no active hand)");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players_with_chips(chips: u32, count: u32) -> Vec<Player> {
        (0..count)
            .map(|id| Player {
                id,
                name: format!("P{id}").into(),
                chips,
            })
            .collect()
    }

    #[test]
    fn dealer_rotates_each_hand() {
        let players = players_with_chips(100, 3);
        let mut game = Game::new([1u8; 32], players);

        assert_eq!(game.dealer_index, 0);
        game.new_hand();
        assert_eq!(game.dealer_index, 1);
        game.new_hand();
        assert_eq!(game.dealer_index, 2);
        game.new_hand();
        assert_eq!(game.dealer_index, 0);
    }
}
