# Poker2

This repo implements a minimal, deterministic Texas Hold'em core (`src/game`) with a Bevy UI (`src/bevy`) and a Matchbox/WebRTC transport (`src/net`). The **source of truth for coding practices and behavior is `src/game`**; other modules are adapters around it.

**Standards (authoritative: `src/game`)**
- Determinism first. Game state advances only via explicit `interface::Message` actions and an explicit RNG seed (`Action::Seed`).
- Small, focused modules. `deck`, `eval`, `hand`, and `game` each own a single responsibility.
- No hidden side effects. State transitions are explicit and logged with `tracing`.
- Fail fast for invariants. Invalid states are surfaced as `HandError` or `unimplemented!` (e.g., tie handling).
- Serialization boundaries are explicit. `interface` is the transport contract and the only module with serde types.

## Spec (Current Behavior)

**Game lifecycle**
- `Game::new(seed, players)` initializes the RNG and player list.
- `Action::Seed(seed)` re-seeds RNG and starts a new hand (`Game::new_hand`).
- `Game::action` routes actions to the active `Hand` if present.
- On `HandResult::Winner`, the pot is awarded and the hand ends.
- On `HandResult::Tie`, the game currently panics (tie resolution is unimplemented).

**Hand lifecycle**
- A hand starts in `PreFlop` and deals two cards to each player.
- Community cards are revealed as the active player index wraps to 0:
  - PreFlop -> Flop (3 cards)
  - Flop -> Turn (1 card)
  - Turn -> River (1 card)
- When the state is `River` and advances again, the hand ends and a winner is evaluated.

**Betting rules (current)**
- `Check`, `Call`, `Fold`, `Raise(amount)` are supported.
- `Raise` is implemented as `Call` + additional `amount`.
- `current_bet` is the max of all player bets.
- If a player cannot fully call/raise, they go all-in automatically.
- There are no blinds/antes, side pots, or bet size validation beyond available chips.

**Winner evaluation**
- `eval::winner` computes best 5-card hand from 7 cards and returns a single winner index.
- Ties return `None` and are surfaced as `HandResult::Tie` (not yet handled in `Game`).

## Structure

**`src/game` (source of truth)**
- `mod.rs` re-exports the public API (`Game`, `Player`, `PlayerHandInfo`, `Card`, `Rank`, `Suit`).
- `deck.rs` implements a standard 52-card deck with shuffle via RNG.
- `eval.rs` contains a minimal Texas Hold'em evaluator, returning a unique winner or tie.
- `interface.rs` defines the transport contract (`Action`, `Message`).
- `hand.rs` drives betting, turn order, community cards, and determines a winner.
- `game.rs` manages players, RNG, and hand lifecycle.

**`src/net` (transport adapter)**
- Matchbox/WebRTC-based networking for broadcasting `interface::Message`.
- Derives local player id from deterministic peer ordering.
- Encodes messages into a compact binary format (action tag + payload).
- Applies actions locally before broadcasting (optimistic local update).

**`src/bevy` (UI adapter)**
- Bevy plugin that wires UI controls to `NetAction`.
- Displays players, current hand status, active turn, local hand, and river.
- The host generates RNG seeds and starts hands.

## Data Contracts

**`interface::Action`**
- `Seed([u8; 32])`: resets RNG and starts a new hand.
- `Check`, `Call`, `Fold`, `Raise(u32)`: player actions.

**`interface::Message`**
- `player_id: u32`
- `seq: u64` monotonic per sender (assigned in `NetGame`)
- `action: Action`

## Known Gaps (intentional or pending)
- Tie handling is unimplemented in `Game` and will panic on ties.
- No blinds/antes, side pots, min-raise rules, or betting round completion logic.
- No authority/consensus beyond optimistic local apply + broadcast.

