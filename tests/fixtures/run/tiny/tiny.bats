#!/usr/bin/env bats
bats_require_minimum_version 1.5.0

setup() { SCRIPT="$BATS_TEST_DIRNAME/tiny.sh"; }

@test "名前を渡すと挨拶する" {
  run bash "$SCRIPT" world
  [ "$status" -eq 0 ]
  [[ "$output" == *"hello world"* ]]
}

@test "名前なしは使い方を出して終了コード2" {
  run --separate-stderr bash "$SCRIPT"
  [ "$status" -eq 2 ]
  [[ "$stderr" == *usage* ]]
}

@test "第2引数があれば extra を出す" {
  run bash "$SCRIPT" world 5
  [[ "$output" == *"extra=5"* ]]
}
