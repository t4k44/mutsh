# 進捗状況

最終更新: 2026-12-06 / 対象バージョン: 0.1.0

Python 版 `mutate`(0.3.1)を Rust(`mutsh`)に移行している。計画は A〜F の 6 段階で、A〜E と F1 が完了。これからやることは `docs/TODO.md`。

| 段階 | 内容 | 状態 | 確かめたこと |
|---|---|---|---|
| A | CLI(clap・`--version`・`completion`)、rules JSON の読み込み | 完了 | 単体テスト + CLI テスト |
| B | tree-sitter での解析(bash: コメント・文字列・jq / fish: コメント) | 完了 | 13 入力で Python 版と一致 |
| C | 変異の生成と `list` | 完了 | 13 入力 × 7 オプションで全項目が一致。`list` の表示もバイト一致 |
| D | 実行と判定(`run`) | 完了 | 6 組み合わせで mutant ごとの status が一致 |
| E | 台帳・再開・出力(`ignore` / `--rerun` / `--lines` / `report`) | 完了 | Python 版の結果 JSON・台帳・quickfix と互換 |
| F | 突き合わせ・仕上げ | 進行中(F1 完了、F2・F3 未着手) | F1: Python 版 157 件との対応表を作り、足りない形を corpus と 3 件のテストで補った(下の「F1」) |

## 現在の数字

- テスト 154 件(単体 111、`tests/cli.rs` 16、`tests/run_e2e.rs` 19、`tests/report_golden.rs` 4、golden の analysis / mutants / list / run が各 1)。すべて通る。
- `cargo fmt --check`、`cargo clippy --all-targets` も通る(警告 0)。
- コードは `src/` 約 4,800 行、`tests/` 約 1,150 行。
- 実行時間(サンドボックス、release、`--jobs 2`): `run` は tiny で Python 1.65s / Rust 1.21s、jqdemo で 1.43s / 0.97s。`list ftest.fish` は 0.24s / 0.01s。テストの実行が大半なので、`run` の差は小さい。

## 実プロジェクトでの確認(ユーザーの環境)

- `lifelog.sh`(`tests/lifelog.bats`)で `tools/compare_run.fish` が `same`。既定(killed 109 / skipped 2)と、`--strings all --jq ops`(killed 181 / skipped 2)の両方。
- `lifelog.sh`、`ftest.fish`、`~/bin/*.sh`、`~/.config/fish/functions/*.fish` で、解析と mutant の生成(7 通り)が Python 版と一致。
- ftest プロジェクトで、Python 版が書いた既存の結果 JSON と台帳がそのまま読めた。`report` は 77 件(killed 70 / timeout 5 / equivalent 2 / survived 0、score 100.0%)。`run --rerun` は 75 件を引き継いだ。
- golden を、ユーザー環境の依存で作り直しても差なし。

## 段階ごとの記録

### A: CLI と rules
- clap の derive。`list` / `run` / `report` / `ignore` / `completion <SHELL>`。真偽値の対は、既定と逆にする側だけを持つ(`--no-pragma`、`--no-abort`)。
- rules JSON は `serde` で読み、正規表現は事前にコンパイルする。`rules/` は Python 版のコピーで、バイナリに埋め込む。

### B: 構文解析
- `analyze`(bash)と `analyze_fish`(comment だけ)。位置はバイト単位で持つ。
- Python 版に `tools/dump_analysis.py` を足し、出力を golden にして照合する形にした。`tree-sitter-fish` 3.6.0 と、Python 側の `tree-sitter-language-pack` の fish は、用意した入力で同じ結果。

### C: 変異の生成
- `generate`、pragma、ID(Python 版と同じ sha1)、`jq_scan` を移植。`mutsh list` は Python 版の `mutate list` と同じ出力。
- 差分テストで見つかった違い: CRLF(Python 版は読むときに LF へ変換する。Rust 版は元のまま保つ)、制御文字 `\x1c`〜`\x1f`(Python の `strip()` は空白として扱う)。どちらも意図的な差として README に記録した。

### D: 実行と判定
- ベースライン確認 → 並列実行 → 進捗表示 → 結果 JSON。bats / ftest、timeout、unviable(bash・fish・jq)。
- Ctrl-C は、実行中のテストを孫ごと止め、そこまでの結果を書いて 130。
- 作業ディレクトリの複製は、ワーカーごとに1つ持つ形(Python 版の「借りて返す」仕組みは不要だった)。
- unviable と timeout を起こすカスタムルール(`tests/fixtures/run/edge/`)で、Python 版と status が一致することを確認。

### E: 台帳・再開・出力
- `plan.rs`: 台帳 > pragma > 前回の結果の引き継ぎ > 実行 の優先順位。`--rerun`(killed / timeout / unviable を引き継ぎ、survived と新規だけ回す)、`--lines`。
- 台帳と結果 JSON は Python 版と同じ形のまま。Python 版が書いたものを、同じバイト列で書き戻せる。
- `report`: 件数・score・時間・生き残りの diff、`--quickfix`、`--slowest`。`run` の最後の表示は `report` と同じ。

### F1: Python 版のテストとの突き合わせ
- `uv run pytest --collect-only -q` で 157 件(TODO の 155 件は誤り。jqdemo のモードが 5 つ)。Rust 側の単体テスト・E2E・golden の入力と対応づけ、`docs/python-test-mapping.md` にまとめた。結果は、対応済み 143 / 追加しない 10(理由を表に記載)/ 不要 4(Python 固有)。
- corpus に `jq_strings_edge.sh`(jq プログラムの検出 19 行、文字列の種類 6 行)と `pragma_fish.fish` を足し、Python 版と照合した。差は無く、golden は新しい入力の分だけが増えた(`>& 2`、連結、`>out.txt`、fish の関数内 pragma を含む)。
- テストを 3 件足した: `slow_tests` が結果に入ること(E2E)、`--rerun` でテストを足すと生き残りが検出されること(E2E)、`timing_stats` の丸め(store)。
- Python 版との差は見つからなかった。疑っていた `find_all` の重なりと `>& 2` の扱いも、Rust 側は Python 版と同じだった。

## Python 版側の変更

- `mutate` 0.3.1: 結果 JSON と台帳の既定の置き場所を、root 直下から `tests/` へ移した(`tests/mutate-results.json`、`tests/.mutate-ignore.json`)。`report` と `ignore` に `--root` を追加。
- `tools/dump_analysis.py`、`tools/dump_mutants.py` を追加(Rust 版との照合用)。

## 方針の決定(ユーザー)

- 名前は `mutsh`。
- Python 版の出力を正解に照合するが、微妙な差は気にせず、Rust で自然な実装を優先する。
- 結果 JSON と台帳は Python 版の形にこだわらなくてよい(実際は同じ形のまま)。台帳は手修正でもよい。
- Python 版は ftest プロジェクトくらいでしか使っていない。

## 起きたことと対処(次に気をつけること)

- `compare_analysis.fish` が、両方の実行が失敗したときに「same」と出していた → 終了コードを見て、`ERROR` / `MISSING` と出すように修正。
- Ctrl-C のテストで、別のプロセスの引数に数字が含まれて誤検出した → 引数の完全一致で探すように修正。
- ユーザー環境で、古いバイナリのまま動かしてテストが部分的に落ちた → 先に `cargo build --release` する(`AGENTS.md` のルール 8)。
- Edition 2024 で `gen` が予約語だった → フィールド名を `generate` などに変更。
- `tree-sitter` 0.27 が Rust 1.90 を要求 → `rust-version = "1.90"`。
