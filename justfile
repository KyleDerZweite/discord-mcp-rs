set shell := ["bash", "-euo", "pipefail", "-c"]

# Idempotent initial / worktree setup
setup:
    cargo fetch --locked

# Run locally over stdio
dev:
    cargo run --locked -- --transport stdio

# Fast local check gate
check-changed: lint test

alias check := check-changed

# Full check gate (matches CI)
check-all: check-changed build

fmt:
    cargo fmt --all

lint:
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings

test:
    cargo test --locked --all-targets

build:
    cargo build --locked --release

clean:
    cargo clean
