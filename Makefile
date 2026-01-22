.PHONY: fmt lint check test

fmt:
	cargo fmt

lint:
	cargo clippy --workspace --all-targets --all-features -- -D warnings

check:
	cargo check --workspace

test:
	cargo test --workspace
