#!/usr/bin/env bash
# Tudo que o CI confere. A tela é compilada antes do Rust porque o Tauri embute app/dist.
set -euo pipefail
cd "$(dirname "$0")/.."

npm --prefix app ci
npm --prefix app run check
npm --prefix app test
npm --prefix app run build
npm --prefix app exec -- playwright install ${CI:+--with-deps}
npm --prefix app run test:screens
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
