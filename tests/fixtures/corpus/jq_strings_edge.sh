#!/usr/bin/env bash
# jq プログラムの検出と、文字列の種類(message / data)の境界。Python 版のテストにある形を、1 行ずつ並べた題材

# ---- jq: オプションの読み飛ばしと、変数の収集
jq -r --indent 2 '.a'
jq --slurpfile f x.json '.b'
jq --rawfile r x '.c'
jq --arg a 1 --argjson b 2 '.h'
jq --arg k 'val' '.b2'
jq -n '.d'
jq -nr '.e'
jq -n -r '.a2'
jq -L dir '.i'
jq <<<"$x" '.g'
jq -r '.a3' | jq '.b3'

# ---- jq: プログラムと見なさないもの
jq -f prog.jq data.json
jq .f
jq "$p"
jq foo '.a4'
jq --arg x
jq --arg
jq
grep '.x'

# ---- 文字列の種類
echo pre"msg"post >&2
ls "x" >&2
echo "y" >out.txt
echo "z" >& 2
echo "w" 2>&1
printf '' >&2
