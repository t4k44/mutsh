#!/usr/bin/env bash
# unviable(構文エラー・jq の構文エラー)と timeout を起こすための題材。rules.json の変異と組み合わせる
name="$1"
if [[ -n "$name" ]]; then
  echo "hello $name"
fi
echo "done"
jq -r '.a | tostring' <<<'{"a":1}'
