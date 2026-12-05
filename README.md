# mutsh

bash / fish スクリプト用のミューテーションテスト(Python 版 `mutate` の Rust 版)。

開発中。進み具合:

- [x] A: CLI(clap、`--version`、`completion`)、ルール JSON の読み込み
- [x] B: tree-sitter での解析(bash: コメント・文字列・jq / fish: コメント)
- [x] C: 変異の生成(`mutsh list` まで。Python 版の `mutate list` と同じ出力)
- [x] D: 実行と判定(`mutsh run`: bats / ftest、タイムアウト、並列、Ctrl-C、結果 JSON)
- [x] E: 台帳(`ignore`)・再開(`--rerun` / `--lines`)・出力(`report` / `--quickfix` / `--slowest`)
- [ ] F: 残りの確認(Python 版のテストとの突き合わせ、mutate 自身への適用)

## 開発

    cargo test
    cargo run --example dump_analysis -- FILE      # 解析結果を JSON で見る
    cargo run --example dump_mutants -- FILE --all-combos   # mutant の生成結果を JSON で見る

Python 版との照合(正解は Python 版の出力。`tests/golden/analysis/`):

    tools/regen_golden.fish MUTATE_DIR                  # 正解の作り直し(uv が要る)
    tools/compare_analysis.fish MUTATE_DIR FILE...      # 任意のファイルで、解析結果を Python 版と比べる
    tools/compare_mutants.fish MUTATE_DIR FILE...       # 任意のファイルで、mutant の生成を Python 版と比べる(7 通り)
    tools/compare_run.fish MUTATE_DIR TARGET TESTS...   # プロジェクトのルートで、run の結果(status)を Python 版と比べる

`run` の golden テストと E2E テストは、bats・fish・jq が PATH にあれば動く(無ければ飛ばす)。

`MUTATE_DIR` は Python 版のリポジトリ(`tools/dump_*.py` があるディレクトリ)。

Rust で自然に書いた結果が Python 版と違ってよいときは、正解の方を作り直す。

## Python 版と意図的に違うところ

- **位置はバイト単位**(内部)。結果 JSON の `col` は文字単位で、Python 版と同じ。
- **CRLF**: 元のまま保つ(行末の `\r` は改行の一部)。Python 版は読むときに LF へ変換する。
- **空白**: `\x1c`〜`\x1f` は、Python の `strip()` では空白、こちらでは空白ではない。
- **jq の数**: i64 に収まらない数と、ASCII 以外の数字は対象にしない(Python 版は任意精度で、Unicode の数字も数える)。
- **root の外の対象**: Python 版は traceback、こちらはエラーメッセージ(終了コード 2)。
- **`mutsh list | head`**: 読み手が先に閉じても、静かに終わる。
- **テストの stdin** は閉じる(Python 版は端末を引き継いでいた)。出力が UTF-8 でなくても、置き換えて読む。
- **Ctrl-C**: 実行中のテストを孫プロセスごと止めて、そこまでの結果を書き、終了コード 130。2 回目で即終了。
- **対象がシンボリックリンク**のとき、リンクを外して書く(Python 版はリンク先を書き換える)。FIFO・ソケットは複製しない。
- **結果 JSON・台帳** の形は Python 版と同じ(互換にはこだわらないが、いまはキーの並びまで同じ。Python 版の台帳はそのまま使える)。
- **`--lines`** は `42` / `100-150`。不正な範囲(`0`、`5-3`、数字でないもの)はエラー。
- **表示**: `report` の表は rich ではなく、素のテキスト(端末ならば diff に色を付ける。`NO_COLOR` で止まる)。件数・score・時間の行は Python 版と同じ書き方。
- **構文チェック**(`bash -n` / `fish --no-execute`)には 30 秒の上限がある。
