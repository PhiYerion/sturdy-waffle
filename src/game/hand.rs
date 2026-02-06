use crate::game::{
    deck::{Card, Deck, DeckError},
    eval::best_rank,
    game::Player,
    interface,
};
use tracing::{debug, info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandState {
    PreFlop,
    Flop,
    Turn,
    River,
}

struct PlayerHand {
    player_id: u32,
    chips: u32,
    bet: u32,
    cards: [Card; 2],
    folded: bool,
}

impl PlayerHand {
    fn new(player_id: u32, chips: u32, deck: &mut Deck) -> Result<Self, DeckError> {
        Ok(Self {
            player_id,
            chips,
            cards: [deck.pop()?, deck.pop()?],
            bet: 0,
            folded: false,
        })
    }
}

pub struct Hand {
    state: HandState,
    deck: Deck,
    river: Vec<Card>,
    players: Vec<PlayerHand>,
    active_player: usize,
    dealer_index: usize,
    round_start: usize,
    preflop_first: usize,
    postflop_first: usize,
    last_action: Option<interface::Action>,
    pot: u32,
    current_bet: u32,
    min_raise: u32,
    base_min_raise: u32,
    round_acted: Vec<bool>,
    contributed: Vec<u32>,
}

#[derive(Debug)]
pub enum HandError {
    DeckError(DeckError),
    OutOfTurn,
    OutOfChips,
    InvalidCheck,
    RaiseTooSmall,
    GameEnded,
    GameAdvancedBeyondEnd,
}

pub struct WinnerInfo {
    pub player_idx: usize,
    pub pot_won: u32,
}

pub struct Payout {
    pub player_idx: usize,
    pub amount: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct PlayerHandInfo {
    pub player_id: u32,
    pub chips: u32,
    pub bet: u32,
    pub folded: bool,
}

pub enum HandResult {
    Winner(WinnerInfo),
    Payouts(Vec<Payout>),
    Tie,
    Error(HandError),
    Continue,
}

impl Hand {
    pub fn new<'a, R: rand::Rng + ?Sized>(
        rng: &mut R,
        players: impl IntoIterator<Item = &'a Player>,
        dealer_index: usize,
        small_blind: u32,
        big_blind: u32,
        ante: u32,
    ) -> Self {
        let mut deck: Deck = rng.random();
        let mut players: Vec<PlayerHand> = players
            .into_iter()
            .map(|player| PlayerHand::new(player.id, player.chips, &mut deck).unwrap())
            .collect();

        let player_count = players.len().max(1);
        let dealer_index = dealer_index % player_count;
        let (small_blind_idx, big_blind_idx, preflop_first, postflop_first) = match player_count {
            1 => (dealer_index, dealer_index, dealer_index, dealer_index),
            2 => {
                let sb = dealer_index;
                let bb = (dealer_index + 1) % player_count;
                (sb, bb, sb, bb)
            }
            _ => {
                let sb = (dealer_index + 1) % player_count;
                let bb = (dealer_index + 2) % player_count;
                let utg = (dealer_index + 3) % player_count;
                (sb, bb, utg, sb)
            }
        };

        let mut pot = 0u32;
        let mut current_bet = 0u32;
        let base_min_raise = big_blind.max(1);
        let mut min_raise = base_min_raise;
        let mut contributed = vec![0u32; players.len()];

        if ante > 0 {
            for (idx, player) in players.iter_mut().enumerate() {
                let forced = ante.min(player.chips);
                if forced > 0 {
                    player.chips -= forced;
                    player.bet += forced;
                    pot += forced;
                    contributed[idx] = contributed[idx].saturating_add(forced);
                    debug!(player_id = player.player_id, idx, amount = forced, "hand: ante");
                }
            }
        }

        let post_blind = |idx: usize, amount: u32, players: &mut [PlayerHand], pot: &mut u32, contributed: &mut [u32]| {
            let player = &mut players[idx];
            let forced = amount.min(player.chips);
            player.chips -= forced;
            player.bet += forced;
            *pot += forced;
            contributed[idx] = contributed[idx].saturating_add(forced);
            forced
        };

        let sb_paid = if small_blind > 0 {
            post_blind(small_blind_idx, small_blind, &mut players, &mut pot, &mut contributed)
        } else {
            0
        };
        if sb_paid > 0 {
            debug!(idx = small_blind_idx, amount = sb_paid, "hand: small blind");
        }

        let bb_paid = if big_blind > 0 {
            post_blind(big_blind_idx, big_blind, &mut players, &mut pot, &mut contributed)
        } else {
            0
        };
        if bb_paid > 0 {
            debug!(idx = big_blind_idx, amount = bb_paid, "hand: big blind");
        }

        current_bet = current_bet.max(bb_paid);

        let mut hand = Self {
            state: HandState::PreFlop,
            river: Vec::with_capacity(5),
            deck,
            players,
            active_player: preflop_first,
            dealer_index,
            round_start: preflop_first,
            preflop_first,
            postflop_first,
            last_action: None,
            pot,
            current_bet,
            min_raise,
            base_min_raise,
            round_acted: Vec::new(),
            contributed,
        };
        hand.reset_round_acted();
        debug!(player_count = hand.players.len(), "hand: created");
        hand
    }

    fn flop(&mut self) -> Result<(), DeckError> {
        self.deck.pop()?; // burn
        for _ in 0..3 {
            self.river.push(self.deck.pop()?);
        }
        Ok(())
    }

    fn turn_or_river(&mut self) -> Result<(), DeckError> {
        self.deck.pop()?; // burn
        self.river.push(self.deck.pop()?);
        Ok(())
    }

    fn advance_state(&mut self) -> Result<(), HandError> {
        self.state = match self.state {
            HandState::PreFlop => {
                self.flop().unwrap();
                debug!("hand: advanced to flop");
                HandState::Flop
            }
            HandState::Flop => {
                self.turn_or_river().unwrap();
                debug!("hand: advanced to turn");
                HandState::Turn
            }
            HandState::Turn => {
                self.turn_or_river().unwrap();
                debug!("hand: advanced to river");
                HandState::River
            }
            HandState::River => return Err(HandError::GameEnded),
        };

        self.current_bet = 0;
        self.min_raise = self.base_min_raise;
        for player in &mut self.players {
            player.bet = 0;
        }
        self.reset_round_acted();
        Ok(())
    }

    fn next_active_from(&self, start: usize) -> Result<usize, HandError> {
        if self.players.is_empty() {
            return Err(HandError::GameEnded);
        }
        let mut idx = start;
        for _ in 0..self.players.len() {
            if !self.players[idx].folded {
                return Ok(idx);
            }
            idx = (idx + 1) % self.players.len();
        }
        Err(HandError::GameEnded)
    }

    fn round_start_for_state(&self) -> usize {
        match self.state {
            HandState::PreFlop => self.preflop_first,
            HandState::Flop | HandState::Turn | HandState::River => self.postflop_first,
        }
    }

    fn reset_round_acted(&mut self) {
        self.round_acted.clear();
        self.round_acted.reserve(self.players.len());
        for player in &self.players {
            self.round_acted.push(player.folded || player.chips == 0);
        }
    }

    fn mark_acted(&mut self, player_id: usize) {
        if let Some(slot) = self.round_acted.get_mut(player_id) {
            *slot = true;
        }
    }

    fn reset_for_raise(&mut self, raiser_id: usize) {
        for (idx, player) in self.players.iter().enumerate() {
            self.round_acted[idx] = player.folded || player.chips == 0;
        }
        self.mark_acted(raiser_id);
    }

    fn betting_round_complete(&self) -> bool {
        for (idx, player) in self.players.iter().enumerate() {
            if player.folded || player.chips == 0 {
                continue;
            }
            if player.bet < self.current_bet {
                return false;
            }
            if !self.round_acted[idx] {
                return false;
            }
        }
        true
    }

    fn advance(&mut self) -> Result<(), HandError> {
        if self.players.is_empty() {
            return Err(HandError::GameEnded);
        }

        if self.betting_round_complete() {
            self.advance_state()?;
            self.round_start = self.round_start_for_state();
            self.active_player = self.next_active_from(self.round_start)?;
            return Ok(());
        }

        let next = self.next_active_from((self.active_player + 1) % self.players.len())?;
        self.active_player = next;

        debug!(
            active_player = self.active_player,
            "hand: advanced active player"
        );

        Ok(())
    }

    fn raise(&mut self, player_id: usize, amount: u32) -> Result<(), HandError> {
        if amount < self.min_raise {
            return Err(HandError::RaiseTooSmall);
        }
        self.call(player_id)?;
        let player_hand = &mut self.players[player_id];
        if amount > player_hand.chips {
            return Err(HandError::OutOfChips);
        }
        player_hand.chips -= amount;
        player_hand.bet += amount;
        self.pot += amount;
        self.contributed[player_id] = self.contributed[player_id].saturating_add(amount);
        self.current_bet = self.current_bet.max(player_hand.bet);
        self.min_raise = amount;
        debug!(player_id, amount, pot = self.pot, "hand: raise");

        Ok(())
    }

    fn fold(&mut self, player_id: usize) {
        debug!(player_id, "hand: fold");
        self.players[player_id].folded = true;
    }

    fn call(&mut self, player_id: usize) -> Result<(), HandError> {
        let player_hand = &mut self.players[player_id];
        if player_hand.bet >= self.current_bet {
            return Ok(());
        }
        let to_call = self.current_bet - player_hand.bet;
        if to_call > player_hand.chips {
            return Err(HandError::OutOfChips);
        }
        player_hand.chips -= to_call;
        player_hand.bet += to_call;
        self.pot += to_call;
        self.contributed[player_id] = self.contributed[player_id].saturating_add(to_call);
        debug!(player_id, to_call, pot = self.pot, "hand: call");

        Ok(())
    }

    fn all_in(&mut self, player_id: usize) {
        let player_hand = &mut self.players[player_id];
        let all_in_amount = player_hand.chips;
        player_hand.bet += all_in_amount;
        player_hand.chips = 0;
        self.pot += all_in_amount;
        self.contributed[player_id] = self.contributed[player_id].saturating_add(all_in_amount);
        self.current_bet = self.current_bet.max(player_hand.bet);
        info!(
            player_id,
            amount = all_in_amount,
            pot = self.pot,
            "hand: all-in"
        );
    }

    fn player_index(&self, player_id: u32) -> Result<usize, HandError> {
        self.players
            .iter()
            .position(|player| player.player_id == player_id && !player.folded)
            .ok_or(HandError::OutOfTurn)
    }

    fn remaining_active(&self) -> usize {
        self.players.iter().filter(|player| !player.folded).count()
    }

    fn remaining_active_all_in(&self) -> bool {
        self.players
            .iter()
            .filter(|player| !player.folded)
            .all(|player| player.chips == 0)
    }

    fn remaining_winner_idx(&self) -> Option<usize> {
        self.players
            .iter()
            .enumerate()
            .find(|(_, player)| !player.folded)
            .map(|(idx, _)| idx)
    }

    pub fn action(&mut self, msg: interface::Message) -> HandResult {
        debug!(player_id = msg.player_id, action = ?msg.action, "hand: action");
        let player_idx = match self.player_index(msg.player_id) {
            Ok(idx) => idx,
            Err(err) => return HandResult::Error(err),
        };

        if player_idx != self.active_player {
            return HandResult::Error(HandError::OutOfTurn);
        }

        let res = match msg.action {
            interface::Action::Check => {
                if self.players[player_idx].bet < self.current_bet {
                    Err(HandError::InvalidCheck)
                } else {
                    Ok(())
                }
            }
            interface::Action::Call => self.call(player_idx),
            interface::Action::Fold => Ok(self.fold(player_idx)),
            interface::Action::Raise(amount) => self.raise(player_idx, amount),
            interface::Action::Seed(_) => {
                panic!("Seeding action should not be handled in Hand")
            }
        };

        match res {
            Ok(_) => {
                self.last_action = Some(msg.action);
                match msg.action {
                    interface::Action::Raise(_) => self.reset_for_raise(player_idx),
                    _ => self.mark_acted(player_idx),
                }
            }
            Err(HandError::OutOfChips) => {
                self.all_in(player_idx);
                self.mark_acted(player_idx);
            }
            Err(e) => return HandResult::Error(e),
        }

        if self.remaining_active() == 1 {
            if let Some(winner_idx) = self.remaining_winner_idx() {
                info!(winner_idx, pot = self.pot, "hand: winner by fold");
                return HandResult::Winner(WinnerInfo {
                    player_idx: winner_idx,
                    pot_won: self.pot,
                });
            }
        }

        if self.remaining_active_all_in() {
            while self.state != HandState::River {
                if let Err(err) = self.advance_state() {
                    return HandResult::Error(err);
                }
            }
            return self.showdown();
        }

        match self.advance() {
            Ok(_) => HandResult::Continue,
            Err(HandError::GameEnded) => {
                self.showdown()
            }
            Err(e) => HandResult::Error(e),
        }
    }

    pub fn river_cards(&self) -> &[Card] {
        self.river.as_slice()
    }

    pub fn pot(&self) -> u32 {
        self.pot
    }

    pub fn current_bet(&self) -> u32 {
        self.current_bet
    }

    pub fn min_raise(&self) -> u32 {
        self.min_raise
    }

    pub fn dealer_index(&self) -> usize {
        self.dealer_index
    }

    pub fn side_pots(&self) -> Vec<u32> {
        let mut levels: Vec<u32> = self.contributed.iter().copied().filter(|&c| c > 0).collect();
        if levels.is_empty() {
            return Vec::new();
        }
        levels.sort_unstable();
        levels.dedup();
        let mut prev = 0u32;
        let mut pots = Vec::new();
        for level in levels {
            let mut pot = 0u32;
            for &c in &self.contributed {
                if c > prev {
                    pot = pot.saturating_add(c.min(level).saturating_sub(prev));
                }
            }
            if pot > 0 {
                pots.push(pot);
            }
            prev = level;
        }
        pots
    }

    pub fn state_label(&self) -> &'static str {
        match self.state {
            HandState::PreFlop => "Pre-flop",
            HandState::Flop => "Flop",
            HandState::Turn => "Turn",
            HandState::River => "River",
        }
    }

    pub fn test_force_showdown(
        &mut self,
        river: [Card; 5],
        player_cards: &[(u32, [Card; 2])],
        contributions: Vec<u32>,
        pot: u32,
        folded: &[u32],
        stacks: &[(u32, u32)],
    ) {
        self.state = HandState::River;
        self.river = river.to_vec();
        for (player_id, cards) in player_cards {
            if let Some(player) = self.players.iter_mut().find(|p| p.player_id == *player_id) {
                player.cards = *cards;
            }
        }
        for player in &mut self.players {
            player.folded = folded.contains(&player.player_id);
            player.bet = 0;
        }
        for (player_id, chips) in stacks {
            if let Some(player) = self.players.iter_mut().find(|p| p.player_id == *player_id) {
                player.chips = *chips;
            }
        }
        self.contributed = contributions;
        self.pot = pot;
        self.current_bet = 0;
        self.min_raise = self.base_min_raise;
        self.round_acted = self.players.iter().map(|_| true).collect();
        self.active_player = self
            .players
            .iter()
            .enumerate()
            .find(|(_, p)| !p.folded)
            .map(|(idx, _)| idx)
            .unwrap_or(0);
    }

    pub fn player_cards(&self, player_id: u32) -> Option<[Card; 2]> {
        self.players
            .iter()
            .find(|player| player.player_id == player_id)
            .map(|player| player.cards)
    }

    pub fn player_chips(&self, player_id: u32) -> Option<u32> {
        self.players
            .iter()
            .find(|player| player.player_id == player_id)
            .map(|player| player.chips)
    }

    pub fn player_hand_info(&self, player_id: u32) -> Option<PlayerHandInfo> {
        self.players
            .iter()
            .find(|player| player.player_id == player_id)
            .map(|player| PlayerHandInfo {
                player_id: player.player_id,
                chips: player.chips,
                bet: player.bet,
                folded: player.folded,
            })
    }

    pub fn active_player_id(&self) -> Option<u32> {
        self.players
            .get(self.active_player)
            .map(|player| player.player_id)
    }

    fn showdown(&self) -> HandResult {
        let active: Vec<usize> = self
            .players
            .iter()
            .enumerate()
            .filter(|(idx, p)| !p.folded && self.contributed[*idx] > 0)
            .map(|(i, _)| i)
            .collect();

        if active.is_empty() {
            return HandResult::Error(HandError::GameEnded);
        }

        if active.len() == 1 {
            return HandResult::Winner(WinnerInfo {
                player_idx: active[0],
                pot_won: self.pot,
            });
        }

        let mut ranks = vec![None; self.players.len()];
        for &idx in &active {
            let rank = best_rank(self.river.as_slice(), &self.players[idx].cards);
            ranks[idx] = Some(rank);
        }

        let mut levels: Vec<u32> = active
            .iter()
            .map(|&idx| self.contributed[idx])
            .filter(|&c| c > 0)
            .collect();
        levels.sort_unstable();
        levels.dedup();

        if levels.is_empty() {
            return HandResult::Winner(WinnerInfo {
                player_idx: active[0],
                pot_won: 0,
            });
        }

        let mut prev = 0u32;
        let mut payouts = vec![0u32; self.players.len()];

        for level in levels {
            let mut pot = 0u32;
            let mut eligible: Vec<usize> = Vec::new();
            for (idx, player) in self.players.iter().enumerate() {
                let c = self.contributed[idx];
                if c > prev {
                    pot = pot.saturating_add(c.min(level).saturating_sub(prev));
                }
                if !player.folded && c >= level {
                    eligible.push(idx);
                }
            }

            if pot == 0 || eligible.is_empty() {
                prev = level;
                continue;
            }

            let mut best_rank = ranks[eligible[0]].unwrap();
            let mut winners: Vec<usize> = vec![eligible[0]];
            for &idx in eligible.iter().skip(1) {
                let rank = ranks[idx].unwrap();
                match rank.cmp(&best_rank) {
                    core::cmp::Ordering::Greater => {
                        best_rank = rank;
                        winners.clear();
                        winners.push(idx);
                    }
                    core::cmp::Ordering::Equal => winners.push(idx),
                    core::cmp::Ordering::Less => {}
                }
            }

            let share = pot / winners.len() as u32;
            let remainder = pot % winners.len() as u32;
            for &idx in &winners {
                payouts[idx] = payouts[idx].saturating_add(share);
            }
            if remainder > 0 {
                winners.sort_unstable();
                payouts[winners[0]] = payouts[winners[0]].saturating_add(remainder);
            }
            prev = level;
        }

        let mut out: Vec<Payout> = payouts
            .into_iter()
            .enumerate()
            .filter(|(_, amount)| *amount > 0)
            .map(|(player_idx, amount)| Payout { player_idx, amount })
            .collect();

        if out.is_empty() {
            return HandResult::Error(HandError::GameEnded);
        }
        if out.len() == 1 {
            let payout = out.pop().unwrap();
            info!(
                winner_idx = payout.player_idx,
                pot = payout.amount,
                "hand: winner"
            );
            return HandResult::Winner(WinnerInfo {
                player_idx: payout.player_idx,
                pot_won: payout.amount,
            });
        }

        info!(payouts = out.len(), pot = self.pot, "hand: side pots");
        HandResult::Payouts(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};
    use crate::game::deck::{Rank, Suit};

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
    fn blinds_and_antes_are_forced() {
        let players = players_with_chips(100, 3);
        let mut rng = StdRng::from_seed([7u8; 32]);
        let hand = Hand::new(&mut rng, players.iter(), 0, 5, 10, 1);

        assert_eq!(hand.pot, 18);
        assert_eq!(hand.current_bet, 10);
        assert_eq!(hand.players[0].bet, 1);
        assert_eq!(hand.players[1].bet, 6);
        assert_eq!(hand.players[2].bet, 11);
    }

    #[test]
    fn betting_round_completes_and_advances_to_flop() {
        let players = players_with_chips(100, 3);
        let mut rng = StdRng::from_seed([9u8; 32]);
        let mut hand = Hand::new(&mut rng, players.iter(), 0, 1, 2, 0);

        assert_eq!(hand.active_player, 0);
        let msg0 = interface::Message {
            player_id: 0,
            seq: 0,
            action: interface::Action::Call,
        };
        assert!(matches!(hand.action(msg0), HandResult::Continue));

        let msg1 = interface::Message {
            player_id: 1,
            seq: 1,
            action: interface::Action::Call,
        };
        assert!(matches!(hand.action(msg1), HandResult::Continue));

        let msg2 = interface::Message {
            player_id: 2,
            seq: 2,
            action: interface::Action::Check,
        };
        assert!(matches!(hand.action(msg2), HandResult::Continue));

        assert_eq!(hand.state, HandState::Flop);
        assert_eq!(hand.river.len(), 3);
        assert_eq!(hand.current_bet, 0);
        assert_eq!(hand.players[0].bet, 0);
        assert_eq!(hand.players[1].bet, 0);
        assert_eq!(hand.players[2].bet, 0);
        assert_eq!(hand.active_player, 1);
    }

    #[test]
    fn raise_must_meet_minimum() {
        let players = players_with_chips(100, 2);
        let mut rng = StdRng::from_seed([11u8; 32]);
        let mut hand = Hand::new(&mut rng, players.iter(), 0, 1, 4, 0);

        let msg0 = interface::Message {
            player_id: 0,
            seq: 0,
            action: interface::Action::Raise(1),
        };
        assert!(matches!(hand.action(msg0), HandResult::Error(HandError::RaiseTooSmall)));
    }

    #[test]
    fn check_is_invalid_when_behind_bet() {
        let players = players_with_chips(100, 2);
        let mut rng = StdRng::from_seed([12u8; 32]);
        let mut hand = Hand::new(&mut rng, players.iter(), 0, 1, 2, 0);

        let msg = interface::Message {
            player_id: 0,
            seq: 0,
            action: interface::Action::Check,
        };
        assert!(matches!(hand.action(msg), HandResult::Error(HandError::InvalidCheck)));
    }

    #[test]
    fn all_in_auto_runs_out_board() {
        let players = players_with_chips(2, 2);
        let mut rng = StdRng::from_seed([13u8; 32]);
        let mut hand = Hand::new(&mut rng, players.iter(), 0, 1, 2, 0);

        let msg = interface::Message {
            player_id: 0,
            seq: 0,
            action: interface::Action::Call,
        };
        let result = hand.action(msg);
        assert!(matches!(result, HandResult::Winner(_) | HandResult::Payouts(_)));
        assert_eq!(hand.river.len(), 5);
    }

    #[test]
    fn side_pots_are_distributed_by_contribution() {
        let players = players_with_chips(100, 3);
        let mut rng = StdRng::from_seed([14u8; 32]);
        let mut hand = Hand::new(&mut rng, players.iter(), 0, 1, 2, 0);

        hand.state = HandState::River;
        hand.river = vec![
            Card { rank: Rank::Two, suit: Suit::Hearts },
            Card { rank: Rank::Three, suit: Suit::Spades },
            Card { rank: Rank::Four, suit: Suit::Diamonds },
            Card { rank: Rank::Five, suit: Suit::Clubs },
            Card { rank: Rank::Nine, suit: Suit::Hearts },
        ];
        hand.players[0].cards = [Card { rank: Rank::King, suit: Suit::Hearts }, Card { rank: Rank::Queen, suit: Suit::Clubs }];
        hand.players[1].cards = [Card { rank: Rank::Nine, suit: Suit::Spades }, Card { rank: Rank::Nine, suit: Suit::Diamonds }];
        hand.players[2].cards = [Card { rank: Rank::Ace, suit: Suit::Hearts }, Card { rank: Rank::King, suit: Suit::Spades }];

        hand.contributed = vec![5, 3, 1];
        hand.pot = 9;

        let result = hand.showdown();
        let HandResult::Payouts(payouts) = result else {
            panic!("expected side pot payouts");
        };

        let mut out = vec![0u32; 3];
        for payout in payouts {
            out[payout.player_idx] = payout.amount;
        }
        assert_eq!(out, vec![2, 4, 3]);
    }

    #[test]
    fn tied_pot_splits_with_remainder_to_lowest_index() {
        let players = players_with_chips(100, 3);
        let mut rng = StdRng::from_seed([15u8; 32]);
        let mut hand = Hand::new(&mut rng, players.iter(), 0, 1, 2, 0);

        hand.state = HandState::River;
        hand.river = vec![
            Card { rank: Rank::Ace, suit: Suit::Hearts },
            Card { rank: Rank::Ace, suit: Suit::Spades },
            Card { rank: Rank::King, suit: Suit::Clubs },
            Card { rank: Rank::Queen, suit: Suit::Diamonds },
            Card { rank: Rank::Two, suit: Suit::Hearts },
        ];
        hand.players[0].cards = [Card { rank: Rank::Ace, suit: Suit::Diamonds }, Card { rank: Rank::Three, suit: Suit::Clubs }];
        hand.players[1].cards = [Card { rank: Rank::Ace, suit: Suit::Clubs }, Card { rank: Rank::Four, suit: Suit::Spades }];
        hand.players[2].cards = [Card { rank: Rank::King, suit: Suit::Spades }, Card { rank: Rank::Jack, suit: Suit::Hearts }];

        hand.contributed = vec![1, 1, 1];
        hand.pot = 3;

        let result = hand.showdown();
        let HandResult::Payouts(payouts) = result else {
            panic!("expected tie split payouts");
        };

        let mut out = vec![0u32; 3];
        for payout in payouts {
            out[payout.player_idx] = payout.amount;
        }
        assert_eq!(out, vec![2, 1, 0]);
    }
}
