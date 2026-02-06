# Repository Guidelines

## Project Structure & Module Organization
- `src/game/`: Core poker engine and coding source of truth (state machine, deck, evaluation, interface contract).
- `src/net/`: Matchbox/WebRTC networking adapter for broadcasting `interface::Message`.
- `src/bevy/`: Bevy UI adapter and input wiring.
- `src/main.rs`: App entry point and default configuration.
- `src/telemetry.rs`: Tracing setup.
- `target/`: Build artifacts.
- Tests: none yet (`tests/` is not present and no `#[test]` modules in `src/`).

## Build, Test, and Development Commands
- `cargo build`  
  Builds the project.
- `cargo run`  
  Runs the Bevy client using settings in `src/main.rs` (e.g., `room_url` defaults to `ws://127.0.0.1:3536/poker`).
- `cargo fmt`  
  Formats Rust code using standard `rustfmt` rules (if installed).

## Coding Style & Naming Conventions
- Follow the patterns in `src/game/` as the authoritative style.
- Prefer small, single‑responsibility modules (`deck`, `eval`, `hand`, `game`).
- Keep state transitions explicit and logged with `tracing`.
- Use Rust naming conventions: `snake_case` for functions/modules, `CamelCase` for types.
- Favor explicit data contracts via `src/game/interface.rs`.

## Testing Guidelines
- No tests are currently defined. When adding tests:
  - Place unit tests in module `mod tests {}` blocks.
  - Consider adding integration tests under `tests/`.
  - Run with `cargo test`.
- Do not change tests when they fail, unless the failure shows we misunderstood Texas Hold'em rules.

## Commit & Pull Request Guidelines
- This repository has no commit history yet, so no established commit message convention.
- Use concise, imperative messages (e.g., `Add hand tie resolution`).
- PRs should include:
  - A short summary of behavior changes.
  - A note on any new configuration or commands.
  - Screenshots only if UI behavior changes (`src/bevy`).

## Architecture Notes
- `src/game` is deterministic and does not depend on the UI or network.
- `src/net` and `src/bevy` are adapters around the core; avoid duplicating game logic there.
