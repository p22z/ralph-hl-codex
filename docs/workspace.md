# Workspace Layout

This repository is a Rust workspace that keeps the SDK core and the
demo/example binaries together.

## Crates
- `crates/hyperliquid-sdk`: core SDK library crate.
- `crates/hyperliquid-examples`: small CLI example binary using the SDK.
- `crates/hyperliquid-demo`: demo binary placeholder for UI integration.

## Local Tooling
- `make fmt`: run rustfmt on the workspace.
- `make lint`: run clippy with warnings denied.
- `make check`: run `cargo check` for typechecking.
- `make test`: run unit tests.
- `scripts/ci.sh`: run the same checks as a local CI hook.

## Examples
- REST info call: `cargo run -p hyperliquid-examples -- rest`
  - Env: `HYPERLIQUID_HTTP_URL` overrides the REST base URL.
- Websocket stream: `cargo run -p hyperliquid-examples -- ws`
  - Env: `HYPERLIQUID_WS_URL` overrides the websocket URL.
  - Env: `HYPERLIQUID_WS_COIN` overrides the stream coin.
- Smoke tests: `cargo test -p hyperliquid-examples`
