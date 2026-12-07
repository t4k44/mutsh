#!/usr/bin/env fish
# scripts/check.fish: CI と同じ検査
set -lx MUTSH_REQUIRE_E2E 1   # bats・fish・jq が無いとき、E2E を飛ばさず失敗にする
cargo fmt --check; and cargo clippy --all-targets -- -D warnings; and cargo test --locked
