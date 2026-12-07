#!/usr/bin/env fish
# テストの件数と行数を数えて、Markdown の断片を出す。
#   fish scripts/stats.fish           標準出力へ(警告・エラーは標準エラー)
#   fish scripts/stats.fish --write   docs/progress.md の <!-- stats:begin --> と <!-- stats:end --> の間を書き換える
# E2E が飛ばされていると(bats・fish・jq が PATH に無いと「skip:」と出して成功扱いになる)、警告を出す。

argparse w/write -- $argv; or exit 2
cd (git rev-parse --show-toplevel); or exit 1

# 1 行目: 合計、2 行目: 内訳
set -l counts (cargo test -- --nocapture 2>&1 | awk '
  /^ +Running / { name = ($2 == "unittests") ? "unit" : $2; sub(/^tests\//, "", name); sub(/\.rs$/, "", name); next }
  /^ +Doc-tests / { name = "doc"; next }
  /skip:/ { skips++ }
  /^test result:/ {
    if ($4 > 0) { detail = detail (detail == "" ? "" : " / ") name " " $4 }
    total += $4
    if ($3 != "ok.") failed = 1
  }
  END {
    print total
    print detail
    if (skips > 0) printf "warning: skip: が %d 件(bats・fish・jq が無いと E2E は飛ばされる)\n", skips > "/dev/stderr"
    exit failed
  }')
if test $status -ne 0
    echo "error: テストが失敗しているので、数えません" >&2
    exit 1
end

set -l src_lines (cat src/**/*.rs | wc -l | string trim)
set -l tests_lines (cat tests/**/*.rs | wc -l | string trim)
set -l block \
    "<!-- stats:begin (scripts/stats.fish --write で更新する。手では書き換えない) -->" \
    "- テスト $counts[1] 件("(date +%F)" 時点): $counts[2]" \
    "- 行数: `src/` $src_lines、`tests/` $tests_lines" \
    "<!-- stats:end -->"

if not set -q _flag_write
    printf '%s\n' $block
    exit 0
end

set -l doc docs/progress.md
if not grep -q 'stats:begin' $doc; or not grep -q 'stats:end' $doc
    echo "error: $doc に stats:begin / stats:end がありません" >&2
    exit 1
end
set -l tmp (mktemp)
printf '%s\n' $block > $tmp.block
awk -v bf=$tmp.block '
  /<!-- stats:begin/ { while ((getline l < bf) > 0) print l; skip = 1; next }
  /<!-- stats:end -->/ { skip = 0; next }
  !skip' $doc > $tmp; and mv $tmp $doc
rm -f $tmp.block
echo "$doc を更新しました" >&2
