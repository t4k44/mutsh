#!/usr/bin/env fish
# Python 版(mutate)の出力を正解として tests/golden/ に書き出す。
#   analysis/  構文解析の結果(tools/dump_analysis.py)
#   mutants/   mutant の生成結果、標準の組み合わせごと(tools/dump_mutants.py --all-combos)
#   list/      `mutate list` の表示(組み合わせは list/cases.txt)
#
# 使い方: tools/regen_golden.fish MUTATE_DIR
#   MUTATE_DIR  Python 版のリポジトリ(tools/dump_analysis.py と pyproject.toml があるディレクトリ)。uv が要る

if test (count $argv) -ne 1
    echo "usage: regen_golden.fish MUTATE_DIR" >&2
    exit 2
end
set -l py (path resolve $argv[1])
for tool in dump_analysis dump_mutants
    if not test -f $py/tools/$tool.py
        echo "error: $argv[1] は Python 版のリポジトリではありません(tools/$tool.py がありません)" >&2
        echo "       git clone したディレクトリを渡してください。例: ~/src/mutate" >&2
        exit 2
    end
end
set -l root (path resolve (status dirname)/..)
set -l corpus $root/tests/fixtures/corpus
set -l golden $root/tests/golden
mkdir -p $golden/analysis $golden/mutants $golden/list

for f in $corpus/*
    set -l name (path basename $f)
    uv run --quiet --project $py python $py/tools/dump_analysis.py $f >$golden/analysis/$name.json
    or begin
        echo "error: $f の解析に失敗しました(Python 版)" >&2
        exit 1
    end
    uv run --quiet --project $py python $py/tools/dump_mutants.py $f --all-combos >$golden/mutants/$name.json
    or begin
        echo "error: $f の mutant 生成に失敗しました(Python 版)" >&2
        exit 1
    end
    echo "wrote analysis/$name.json mutants/$name.json"
end

for line in (string match -rv '^\s*(#|$)' <$golden/list/cases.txt)
    set -l cols (string split -n ' ' -- $line)
    set -l out $golden/list/$cols[1].$cols[2].txt
    # 入力のあるディレクトリで動かす(ID に入る名前をファイル名にそろえる)
    pushd $corpus
    uv run --quiet --project $py python -m mutate list $cols[1] $cols[3..] >$out
    set -l st $status
    popd
    if test $st -ne 0
        echo "error: mutate list $cols[1] $cols[3..] に失敗しました(Python 版)" >&2
        exit 1
    end
    echo "wrote list/$cols[1].$cols[2].txt"
end
