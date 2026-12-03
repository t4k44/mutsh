#!/usr/bin/env fish
# 任意のファイルで、Python 版と Rust 版の解析結果を比べる。
#
# 使い方: tools/compare_analysis.fish MUTATE_DIR FILE...
#   MUTATE_DIR  Python 版のリポジトリ(tools/dump_analysis.py と pyproject.toml があるディレクトリ)
#               ~/.local/bin/mutate のような、インストール済みのコマンドではない
#   FILE...     比べたいファイル(カレントディレクトリからのパス)
#
# 終了コード: 0=全部同じ / 1=差がある / 2=使い方か環境の誤り(ファイルが無い、解析に失敗した、を含む)

if test (count $argv) -lt 2
    echo "usage: compare_analysis.fish MUTATE_DIR FILE..." >&2
    exit 2
end

set -l py (path resolve $argv[1])
if not test -f $py/tools/dump_analysis.py
    echo "error: $argv[1] は Python 版のリポジトリではありません(tools/dump_analysis.py がありません)" >&2
    echo "       git clone したディレクトリを渡してください。例: ~/src/mutate" >&2
    exit 2
end
set -l root (path resolve (status dirname)/..)

cargo build --quiet --example dump_analysis --manifest-path $root/Cargo.toml; or exit 2
set -l tmp (mktemp -d)
set -l diffs 0
set -l errors 0

for f in $argv[2..]
    if not test -f $f
        echo "MISSING  $f  (カレントディレクトリからのパスで指定してください)"
        set errors 1
        continue
    end

    uv run --quiet --project $py python $py/tools/dump_analysis.py $f >$tmp/py.json 2>$tmp/py.err
    set -l py_status $status
    $root/target/debug/examples/dump_analysis $f >$tmp/rs.json 2>$tmp/rs.err
    set -l rs_status $status

    if test $py_status -ne 0; or test $rs_status -ne 0
        # どちらかが失敗したら「同じ」とは言えない(両方失敗でも)
        echo "ERROR    $f"
        test $py_status -ne 0; and begin
            echo "  Python 版が失敗 (status $py_status):"
            sed 's/^/    /' $tmp/py.err
        end
        test $rs_status -ne 0; and begin
            echo "  Rust 版が失敗 (status $rs_status):"
            sed 's/^/    /' $tmp/rs.err
        end
        set errors 1
    else if cmp -s $tmp/py.json $tmp/rs.json
        echo "same     $f"
    else
        echo "DIFF     $f   (< Python / > Rust)"
        diff $tmp/py.json $tmp/rs.json
        set diffs 1
    end
end

rm -rf $tmp
test $errors -ne 0; and exit 2
exit $diffs
