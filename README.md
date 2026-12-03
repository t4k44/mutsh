# mutsh

bash / fish スクリプト用のミューテーションテスト(Python 版 `mutate` の Rust 版)。

開発中。進み具合:

- [x] A: CLI(clap、`--version`、`completion`)、ルール JSON の読み込み
- [x] B: tree-sitter での解析(bash: コメント・文字列・jq / fish: コメント)
- [ ] C: 変異の生成
- [ ] D: 実行と判定(bats / ftest、タイムアウト、並列)
- [ ] E: 台帳・再開・出力
- [ ] F: テストの移植・e2e

## 開発

    cargo test
    cargo run --example dump_analysis -- FILE      # 解析結果を JSON で見る

Python 版との照合(正解は Python 版の出力。`tests/golden/analysis/`):

    tools/regen_golden.fish PATH/TO/mutate                  # 正解の作り直し(uv が要る)
    tools/compare_analysis.fish PATH/TO/mutate FILE...      # 任意のファイルで Python 版と比べる

Rust で自然に書いた結果が Python 版と違ってよいときは、正解の方を作り直す。
