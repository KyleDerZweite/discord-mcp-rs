set shell := ["bash", "-euo", "pipefail", "-c"]

# Idempotent initial / worktree setup
setup:
    cargo fetch

# Run locally over stdio
dev:
    cargo run -- --transport stdio

# Fast local check gate
check:
    cargo fmt --all -- --check
    cargo clippy --all-targets -- -D warnings
    cargo test --all-targets

fmt:
    cargo fmt --all

lint:
    cargo clippy --all-targets -- -D warnings

test:
    cargo test --all-targets

build:
    cargo build --release

clean:
    cargo clean
