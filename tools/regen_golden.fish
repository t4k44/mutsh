#!/usr/bin/env fish
# Python 版(mutate)の解析結果を正解として tests/golden/analysis/ に書き出す。
#
# 使い方: tools/regen_golden.fish MUTATE_DIR
#   MUTATE_DIR  Python 版のリポジトリ(tools/dump_analysis.py と pyproject.toml があるディレクトリ)。uv が要る

if test (count $argv) -ne 1
    echo "usage: regen_golden.fish MUTATE_DIR" >&2
    exit 2
end
set -l py (path resolve $argv[1])
if not test -f $py/tools/dump_analysis.py
    echo "error: $argv[1] は Python 版のリポジトリではありません(tools/dump_analysis.py がありません)" >&2
    echo "       git clone したディレクトリを渡してください。例: ~/src/mutate" >&2
    exit 2
end
set -l root (path resolve (status dirname)/..)

for f in $root/tests/fixtures/analysis/*
    set -l out $root/tests/golden/analysis/(path basename $f).json
    uv run --quiet --project $py python $py/tools/dump_analysis.py $f >$out; or begin
        echo "error: $f の解析に失敗しました(Python 版)" >&2
        exit 1
    end
    echo "wrote $out"
end
