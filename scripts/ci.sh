#!/usr/bin/env bash
# Tudo que o CI confere. A tela é compilada antes do Rust porque o Tauri embute app/dist.
set -euo pipefail
cd "$(dirname "$0")/.."

npm --prefix app ci
npm --prefix app run check
npm --prefix app test
npm --prefix app run build
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
