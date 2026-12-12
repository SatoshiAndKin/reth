#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
workspace=$(mktemp -d "${TMPDIR:-/tmp}/reth-rpc-consumer.XXXXXXXX")
trap 'rm -rf "$workspace"' EXIT
target=${CARGO_TARGET_DIR:-"$root/target"}

mkdir "$workspace/src"
cp "$root/Cargo.lock" "$workspace/Cargo.lock"
cat > "$workspace/Cargo.toml" <<MANIFEST
[package]
name = "reth-rpc-downstream-check"
version = "0.0.0"
edition = "2024"

[workspace]

[dependencies]
reth-rpc = { path = "$root/crates/rpc/rpc", features = ["js-tracer"] }
reth-rpc-layer = { path = "$root/crates/rpc/rpc-layer" }

[features]
sonic-rs = ["reth-rpc/sonic-rs", "reth-rpc-layer/sonic-rs"]
MANIFEST

cat > "$workspace/src/lib.rs" <<'RUST'
pub use reth_rpc::DebugApi;
pub use reth_rpc_layer::{secret_to_bearer_header, JwtAuthValidator};
RUST

cargo check --manifest-path "$workspace/Cargo.toml" --target-dir "$target" "$@"
# Let Cargo resolve the Sonic-only edges in this separate workspace.
cargo check --manifest-path "$workspace/Cargo.toml" --target-dir "$target" --features sonic-rs "$@"
