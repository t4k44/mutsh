#!/usr/bin/env bash
# 変異の題材: 演算子・文の削除・skip 行・jq・文字列
set -e
name="$1"
if [[ -n "$name" ]] && [[ -z "$2" ]]; then
  echo "両方"
fi
[[ -n "$name" ]] && [[ -n "$2" ]] && echo "extra=$2"
[[ -z "$name" || -n "$2" ]] || return 1
if [[ "$a" == "世界" ]] && [[ "$b" == "x" ]]; then echo hit; fi
count=$(( ${3:-1} + 1 ))
total=$(( count + 1 + 1 ))
(( total > 3 )) && echo big
[[ $日本語 > 0 ]] && echo "位置は文字単位"
when=$(date -d "$d -1 day" +%F)
f() {
  return 1
}
eval "$cmd"
query+=(--arg x 1)
ret=$?
argc_foo=bar
[[ "$ret" == 0 ]] && query+=(y)
echo "dup"
echo "dup"
x=$(( 1 + 1 )); y=$(( 2 + 1 ))

x=$(( 1 + 1 ))  # mutate: skip 境界の確認はテスト対象外
# mutate: skip 次のコード行
# 空行とコメントは飛ばす

y=$(( 2 + 1 ))
# mutate: skip-start 一時的に除外
z=$(( 3 + 1 ))
w=$(( 4 + 1 ))
# mutate: skip-end
q=$(( 5 + 1 ))
echo "# mutate: skip" ; r=$(( 6 + 1 ))
cat <<EOF
# mutate: skip
EOF
s=$(( 7 + 1 ))
# mutate:skip
t=$(( 8 + 1 ))
# mutate: skiplike
u=$(( 9 + 1 ))

jq -r '.a >= 2 and .b < 3 | floor' f
jq -r --argjson n 3 '
  map(select(.x == 1 or .y != 2))
  | map(. * 2 / 4)
  | .[0:3]
  | "x + y = \(.a + 1)"
  | "text > with # ops >= inside"
  | .z # 1 + 1 in comment
' f
msg="line1
line2 $x tail"
echo "第一 $x 第二" >&2
printf 'fmt %s\n' "$x" >&2
echo "$a" "x$b" 'raw' "msg" >&2
