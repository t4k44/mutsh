#!/usr/bin/env fish
# 実際のプロジェクトで、Python 版と Rust 版の `run` を回して、mutant ごとの status を比べる。
#
# 使い方: プロジェクトのルート(対象とテストがあるディレクトリ)で
#   compare_run.fish MUTATE_DIR TARGET TESTS [RUN_ARGS...]
#   MUTATE_DIR  Python 版のリポジトリ(pyproject.toml があるディレクトリ)
#   TARGET TESTS RUN_ARGS  `mutsh run` / `mutate run` にそのまま渡す(例: lifelog.sh tests/lifelog.bats --jq ops --strings all)
#
# 両方を実際に回すので、時間がかかる(Python 版 + Rust 版)。結果は一時ディレクトリに書き、プロジェクトは汚さない。
# timeout になった mutant は、負荷で結果が揺れることがある。差が出たら --timeout を長めに指定して、もう一度。
#
# 終了コード: 0=全部同じ / 1=差がある / 2=使い方か環境の誤り(どちらかの実行が失敗した、を含む)

if test (count $argv) -lt 3
    echo "usage: compare_run.fish MUTATE_DIR TARGET TESTS [RUN_ARGS...]" >&2
    exit 2
end
set -l py (path resolve $argv[1])
if not test -f $py/pyproject.toml
    echo "error: $argv[1] は Python 版のリポジトリではありません(pyproject.toml がありません)" >&2
    exit 2
end
set -l root (path resolve (status dirname)/..)
set -l run_args $argv[2..]
for tool in jq uv
    command -q $tool; or begin
        echo "error: $tool が要ります" >&2
        exit 2
    end
end

cargo build --quiet --manifest-path $root/Cargo.toml; or exit 2
set -l tmp (mktemp -d)

echo "Python 版を実行中..." >&2
uv run --quiet --project $py python -m mutate run $run_args --out $tmp/py.json >$tmp/py.out 2>$tmp/py.err
set -l py_status $status
echo "Rust 版を実行中..." >&2
$root/target/debug/mutsh run $run_args --out $tmp/rs.json >$tmp/rs.out 2>$tmp/rs.err
set -l rs_status $status

# 終了コード 1(--fail-under)は、結果が出ているので失敗ではない
for who in py rs
    set -l st (string join '' $who _status)
    if not test -f $tmp/$who.json
        echo "ERROR    $who の実行に失敗しました (exit $$st):" >&2
        sed 's/^/    /' $tmp/$who.err >&2
        rm -rf $tmp
        exit 2
    end
end

set -l q '[.mutants[] | {key: .id, value: .status}] | from_entries'
jq -S $q $tmp/py.json >$tmp/py.map
jq -S $q $tmp/rs.json >$tmp/rs.map
set -l counts (jq -r '[.[]] | group_by(.) | map("\(.[0]) \(length)") | join(", ")' $tmp/rs.map)

if cmp -s $tmp/py.map $tmp/rs.map
    echo "same     $run_args[1]  ($counts)  exit py=$py_status rs=$rs_status"
    rm -rf $tmp
    exit 0
end
echo "DIFF     $run_args[1]  ($counts)"
echo "  id と status(< Python / > Rust)の違い:"
diff $tmp/py.map $tmp/rs.map | rg '^[<>]' | sed 's/^/    /'
echo "  詳細は $tmp に残しました(py.json / rs.json)"
exit 1
