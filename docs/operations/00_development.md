# Development & Operations

## Prerequisites

- [`rustup`](https://rustup.rs/). `rust-toolchain.toml` pins the development and CI toolchain to Rust 1.95.0 with `rustfmt` and `clippy`; rustup selects and installs it automatically. The crate's declared minimum supported Rust version is 1.89 (`rust-version` in `Cargo.toml`).
- [`just`](https://github.com/casey/just) for the task recipes. CI runs `just setup check-all`; without `just`, run the equivalent Cargo commands shown in the root `justfile`.

## Local checks

```bash
just check-changed   # fmt check, clippy, and tests
just check-all       # full CI gate (check-changed + release build)
```

## Running locally

Copy `.env.example` to `.env`, set `DISCORD_TOKEN`, and run:

```bash
# stdio (default)
DISCORD_TOKEN=... cargo run

# streamable-http
DISCORD_TOKEN=... MCP_TRANSPORT=streamable-http MCP_BIND=127.0.0.1:8080 cargo run
```

## Releasing

Tag a commit with `vX.Y.Z` and push the tag (or trigger `.github/workflows/release.yml` manually). GitHub Actions builds cross-platform binaries, generates `checksums.txt`, and publishes the GitHub Release.

Keep the tag and the `version` in `Cargo.toml` identical. The workflow builds the tagged commit but does not edit the manifest, so a mismatched prerelease tag (for example `v0.1.0-alpha.1` against `version = "0.1.0"`) makes the self-updater compare different version strings. Tags containing a hyphen are marked as prereleases automatically.
