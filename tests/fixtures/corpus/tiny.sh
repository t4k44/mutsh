#!/usr/bin/env bash
# 小さな題材。テストはわざと弱くしてある(count 周りは確かめていない)
name="$1"
if [[ -z "$name" ]]; then
  echo "usage: tiny.sh NAME" >&2
  exit 2
fi
[[ -n "$name" ]] && [[ -n "$2" ]] && echo "extra=$2"
count=$(( ${3:-1} + 1 ))
echo "hello $name"
echo "count=$count"
