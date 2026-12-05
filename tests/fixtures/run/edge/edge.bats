#!/usr/bin/env bats

@test "greets" {
  run bash edge.sh x
  [ "$status" -eq 0 ]
  [ "${lines[0]}" = "hello x" ]
}

@test "finishes and prints the jq result" {
  run bash edge.sh
  [ "$status" -eq 0 ]
  [[ "$output" == *"1" ]]
}
