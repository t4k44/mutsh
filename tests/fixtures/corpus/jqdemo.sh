#!/usr/bin/env bash
# jq と文字列の変異を試す題材。stderr のメッセージ("checked")は、わざと確かめていない
items="$1"
limit="${2:-3}"
state=$(jq -r --argjson limit "$limit" 'length as $n | if $n > $limit then "full" else "partial" end' <<<"$items")
echo "state=$state"
echo "checked" >&2
