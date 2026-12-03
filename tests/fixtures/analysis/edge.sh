#!/usr/bin/env bash
# 日本語のコメント: 位置は文字単位に直す
set -euo pipefail

name="世界"   # 行末コメント
greeting="こんにちは、$name!"
echo "$greeting"             # 日本語の文字列と変数展開
echo "名前: $name です" >&2  # stderr のメッセージ
echo "ok" 1>&2
echo "dev" >/dev/stderr
echo "stdout は data"
printf '%s\n' "表示: $name" >&2
printf 'raw %s\n' "$name"
echo ''
echo 'raw 日本語'
echo "# 文字列の中の # はコメントではない"
echo 'it'"'"'s'
echo $'ansi\tc'
url="https://example.com/api?x=$name&y=1"
curl -s "$url" -H "Accept: application/json"

# jq の呼び出し
items='[1,2,3]'
jq -r '.[] | select(. >= 2)' <<<"$items"
jq --arg a "$name" --argjson n 3 'map(. + $n)' <<<"$items"
jq --indent 2 -L lib '.a' file.json
jq -f prog.jq data.json
jq . data.json
jq ".double_quoted" <<<"$items"
jq --arg only
jq -r
state=$(jq -r --argjson limit "$n" 'length as $x | if $x > $limit then "full" else "partial" end' <<<"$items")
cat <<EOF
heredoc 内の "文字列" と # コメント風
EOF
cat <<'EOF'
quoted heredoc
EOF
if [[ "$name" == "世界" ]]; then
  echo "match"   # then
fi
case "$name" in
  "世界") echo "world" ;;
  *) echo 'other' ;;
esac
arr=("a b" 'c d' "$name")
echo "${arr[0]}"
f() { echo "in function" >&2; }
echo "$(echo "nested $name")" >&2
echo "${name}suffix" "pre${name}" "$name$name" "a $name b"
