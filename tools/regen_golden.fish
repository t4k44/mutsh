#!/usr/bin/env fish
# Python 版(mutate)の出力を正解として tests/golden/ に書き出す。
#   analysis/  構文解析の結果(tools/dump_analysis.py)
#   mutants/   mutant の生成結果、標準の組み合わせごと(tools/dump_mutants.py --all-combos)
#   list/      `mutate list` の表示(組み合わせは list/cases.txt)
#   run/       `mutate run` の結果、mutant ごとの status(組み合わせは run/cases.txt。bats・fish・jq が要る)
#   report/    Python 版が書いた結果 JSON・台帳と、`mutate report --quickfix` の出力(同じ入力から)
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
mkdir -p $golden/analysis $golden/mutants $golden/list $golden/run $golden/report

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

# run の結果: 入力のディレクトリを一時ディレクトリに複製して、Python 版を実際に回す
for tool in bats fish jq
    if not command -q $tool
        echo "error: run の正解を作るには $tool が要ります" >&2
        exit 2
    end
end
for line in (string match -rv '^\s*(#|$)' <$golden/run/cases.txt)
    set -l cols (string split -n ' ' -- $line)
    set -l out $golden/run/$cols[1].$cols[2].json
    set -l work (mktemp -d)
    cp -r $root/tests/fixtures/run/$cols[1]/. $work/
    pushd $work
    uv run --quiet --project $py python -m mutate run $cols[3..] --out result.json >/dev/null 2>result.err
    set -l st $status
    popd
    if test $st -ne 0
        echo "error: mutate run $cols[3..] に失敗しました(Python 版)" >&2
        cat $work/result.err >&2
        rm -rf $work
        exit 1
    end
    jq -S '[.mutants[] | {key: .id, value: .status}] | from_entries' $work/result.json >$out
    rm -rf $work
    echo "wrote run/$cols[1].$cols[2].json"
end

# report: Python 版が書く結果 JSON・台帳・quickfix。形式が同じ(読み書きできる)ことの確認に使う
set -l work (mktemp -d)
cp -r $root/tests/fixtures/run/tiny/. $work/
pushd $work
uv run --quiet --project $py python -m mutate run tiny.sh tiny.bats --out results.json >/dev/null 2>result.err
or begin
    popd
    echo "error: mutate run に失敗しました(Python 版)" >&2
    cat $work/result.err >&2
    rm -rf $work
    exit 1
end
uv run --quiet --project $py python -m mutate report results.json --quickfix >quickfix.txt
set -l first_survivor (jq -r '[.mutants[] | select(.status == "survived")][0].id' results.json)
uv run --quiet --project $py python -m mutate ignore $first_survivor --reason 等価:境界は見ない --results results.json --ledger ledger.json >/dev/null
popd
cp $work/results.json $golden/report/tiny.results.json
cp $work/quickfix.txt $golden/report/tiny.quickfix.txt
cp $work/ledger.json $golden/report/tiny.ledger.json
rm -rf $work
echo "wrote report/tiny.results.json tiny.quickfix.txt tiny.ledger.json"
