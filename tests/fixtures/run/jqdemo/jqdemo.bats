#!/usr/bin/env bats
bats_require_minimum_version 1.5.0

setup() { SCRIPT="$BATS_TEST_DIRNAME/jqdemo.sh"; }

@test "件数が上限を超えたら full" {
  run --separate-stderr bash "$SCRIPT" '[1,2,3,4]' 3
  [ "$output" = "state=full" ]
}

@test "件数が上限ちょうどなら partial(境界)" {
  run --separate-stderr bash "$SCRIPT" '[1,2,3]' 3
  [ "$output" = "state=partial" ]
}

@test "上限を省略すると 3" {
  run --separate-stderr bash "$SCRIPT" '[1]'
  [ "$output" = "state=partial" ]
}
