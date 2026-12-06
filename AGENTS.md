# AGENTS.md

mutsh の作業をするエージェント(Claude Code など)向けのガイド。

- 使い方(人向け): `README.md`
- 進み具合と確認の記録: `docs/progress.md`
- これからやること・未決事項: `docs/TODO.md`

作業の前に、この3つを読むこと。

## これは何か

bash / fish スクリプト用のミューテーションテストツール(Rust 製の CLI)。Python 版 `mutate`(別リポジトリ。ローカルでは `~/ghq/github.com/t4k44/mutate`。廃止済みで、最後のタグが残っている)を Rust に移行した。

- 対象のスクリプトに小さな変更(mutant)を入れ、テスト(bats / ftest)が失敗するかを見る。失敗しなければ、そのテストは変更を検出できていない(survived)。
- 変更の種類(演算子など)は、コードではなく `rules/*.json` のデータで持つ。
- バージョン 0.1.1。移行計画の A〜E 段階が完了していて、Python 版の `list` / `run` / `report` / `ignore` に相当する機能がそろっている。
- F1(Python 版のテストとの突き合わせ)は完了。次は `docs/TODO.md` の F2(日常で使う形への仕上げ)と F3(Python 版の廃止)。

## 作業のルール

1. **日本語で書く**。コメント・doc・README・コミットメッセージ・ユーザーへの返答。識別子は英語。
2. **シェルのコマンドは fish の構文で書く**(ユーザーのシェルは fish)。`export X=1`、`$(...)`、`<(...)` などの bash の書き方を渡さない。リポジトリのスクリプトも fish(`tools/*.fish`)。
3. **区切りごとに緑にする**。`cargo fmt --check`、`cargo clippy --all-targets`、`cargo test` のすべてが通り、警告が 0。
4. **Python 版と同じにすることより、Rust で自然に書くことを優先する**(ユーザーの方針)。微妙な差は気にしなくてよい。ただし差を作ったら、README の「Python 版と意図的に違う点」に1行足す。
5. **golden を黙って作り直して通さない**。`tests/golden/` は Python 版の出力。テストが落ちたら、まず原因を調べる。Rust 側の誤りなら直す。Rust の書き方の方が自然なら、差として README に記録して、テストの側で明示する。
6. **方針が分かれる点は、決める前にユーザーへ短く質問する**(1回に1問が目安)。
7. **区切りごとに記録する**。`docs/progress.md` に追記し、`docs/TODO.md` を更新する(完了した項目は progress へ移す)。README にチェックリストは置かない。
8. **実プロジェクトで試すときは、先に `cargo build --release` してから `target/release/mutsh` を使う**。古いバイナリで確認して混乱した前例がある。
9. 外に影響する操作(`cargo publish`、`git push`、Python 版リポジトリの変更)は、頼まれたときだけ行う。
10. `docs/memo.md` はユーザーの個人メモ(`.gitignore` 済み)。読み書きしない。

## コマンド(fish)

```fish
cargo build --release
cargo test
cargo fmt --check; and cargo clippy --all-targets

# E2E が飛ばされていないか(bats・fish・jq が無いと「skip:」と出して成功扱いになる)
cargo test -- --nocapture 2>&1 | rg 'skip:'

# 動かしてみる
cargo run -- list FILE --strings all --jq ops
cargo run --example dump_analysis -- FILE          # 構文解析の結果(JSON)
cargo run --example dump_mutants -- FILE --all-combos

# Python 版との照合(廃止済み。MUTATE_DIR は Python 版の最後のタグを checkout した clone。uv が要る)
tools/regen_golden.fish ~/ghq/github.com/t4k44/mutate        # golden の作り直し
tools/compare_analysis.fish MUTATE_DIR FILE...               # 解析結果を比べる
tools/compare_mutants.fish MUTATE_DIR FILE...                # mutant の生成を、7 通りの組み合わせで比べる
tools/compare_run.fish MUTATE_DIR TARGET TESTS [ARGS...]     # プロジェクトのルートで、run の status を比べる
```

## 構成

`src/lib.rs` に処理を置き、`src/main.rs` は薄く保つ(統合テストと `examples/` から使うため)。

| ファイル | 役割 |
|---|---|
| `cli.rs` | clap の定義(`list` / `run` / `report` / `ignore` / `completion`)。既定のパス `RESULTS` / `LEDGER` |
| `lang.rs` | 言語(bash / fish)の選択、構文チェックのコマンド、埋め込みルール |
| `rules.rs` | rules JSON の読み込み(`rules/rules.json`、`rules/rules-fish.json` は埋め込み) |
| `syntax.rs` | tree-sitter での解析(bash: コメント・文字列・jq / fish: コメント)、`jq_scan` |
| `mutants.rs` | mutant の生成、pragma(`# mutate: skip`)、ID、照合用の JSON 出力 |
| `plan.rs` | `run` の振り分け(台帳 > pragma > 前回の結果の引き継ぎ > 実行)、`--lines` の範囲 |
| `backends.rs` | テストランナー(bats / ftest)の起動コマンドと、生き残りの判定 |
| `exec.rs` | 子プロセスの実行(タイムアウト・中断)、作業ディレクトリの複製、mutant の並列実行 |
| `store.rs` | 結果 JSON・台帳の型と読み書き、集計(score など) |
| `report.rs` | 結果の表示、`--quickfix`、`--slowest` |
| `project.rs` | root からの相対パス |
| `examples/` | `dump_analysis`、`dump_mutants`(Python 版との照合用) |
| `tools/` | 照合用の fish スクリプト |

## 設計上の決定

- **位置はバイト単位**(内部)。結果 JSON の `col` だけ文字単位(1 始まり)。日本語を含む行で食い違わないように、変換は `syntax::byte_to_char` と `mutants` の `col` に集めてある。
- **mutant の ID** は `sha1(target \0 op \0 元の行 \0 行内の出現順 \0 同じ行が何回目か)` の先頭 10 桁。`target` は root からの相対パス(シンボリックリンクを解決した後)。行番号を含まないので、行がずれても同じ mutant を追える。**Python 版と同じ**で、変えると既存の台帳が無効になる。
- **結果 JSON と台帳は、Python 版と同じ形**(`version: 1`、キーの並びまで)。Python 版が書いたものを読めて、同じバイト列で書き戻せる(`tests/report_golden.rs` が保証)。互換は必須ではないが、いまは意図して同じにしてある。形を変えるときは、ユーザーに確認する。
- **既定の置き場所**は root からの `tests/mutate-results.json` と `tests/.mutate-ignore.json`。
- **並列実行**は tokio を使わず、スレッド + `mpsc`。ワーカーごとにプロジェクトの複製(`w0`、`w1`…)を持つ。
- **子プロセス**は `process_group(0)` で新しいプロセスグループにして、タイムアウトと Ctrl-C のときは `killpg(SIGKILL)` で孫ごと止める。stdin は閉じる。
- **Ctrl-C**は `ctrlc` でフラグを立て、実行中のテストを止め、そこまでの結果を書いて終了コード 130。2 回目で即終了。
- **生き残りの判定**: bats は終了コード 0。ftest は終了コード 0 かつ、集計行 `Passed: N, Failed: 0` の N がベースラインと一致(途中で `exit 0` したものを検出するため)。
- **unviable**: `bash -n` / `fish --no-execute` が失敗、または jq の mutant で jq のコンパイルが終了コード 3。テストは回さない。
- **score** = (killed + timeout) / (killed + timeout + survived)。unviable・equivalent・skipped は含めない。
- **タイムアウト**: ベースラインは 120 秒、mutant は `max(30, ベースライン × 10)` 秒(`--timeout` で上書き)。
- **Unix 前提**(プロセスグループ、シンボリックリンク、パーミッション)。

## テスト

| 層 | 場所 | 何を確かめるか |
|---|---|---|
| 単体 | `src/*.rs` の `#[cfg(test)]` | 各モジュールの仕様。Python 版のテストを移したものを含む |
| golden(解析) | `tests/analysis_golden.rs` | 構文解析の結果が Python 版と一致 |
| golden(mutant) | `tests/mutants_golden.rs` | 15 入力 × 7 オプションで mutant の全項目が一致 |
| golden(list) | `tests/list_golden.rs` | `list` の表示が一致 |
| golden(run) | `tests/run_golden.rs` | `run` の mutant ごとの status が一致(bats・fish・jq が要る) |
| golden(report) | `tests/report_golden.rs` | Python 版の結果 JSON・台帳・quickfix との互換 |
| E2E | `tests/run_e2e.rs`、`tests/cli.rs` | 終了コード、結果 JSON、台帳・再開・行範囲、Ctrl-C など |

- 入力は `tests/fixtures/corpus/`(解析・mutant・list)と `tests/fixtures/run/`(run)。正解は `tests/golden/`。
- Python 版のテスト 157 件との対応は `docs/python-test-mapping.md`。Python 版を廃止する前に、足りない形が見つかったら corpus に足して照合する(`tools/compare_*.fish` → `tools/regen_golden.fish`、golden は新しい入力の分だけが増えること)。
- golden の作り方は `tools/regen_golden.fish`。組み合わせは `tests/golden/list/cases.txt` と `tests/golden/run/cases.txt`。
- **bats・fish・jq が PATH に無いと、E2E と golden(run)は「skip:」と出して成功扱いになる**。全部走ったかは `-- --nocapture` で確認する。

## 落とし穴

- Edition 2024 では **`gen` が予約語**。変数名・フィールド名に使えない(`generate` などにする)。
- `tree-sitter` 0.27 は Rust 1.90 以上。`rust-version = "1.90"`。`std::io::pipe`(1.87 以上)も使っている。
- `tree-sitter-fish` 3.x は古い形のバインディングで、`tree_sitter_fish::language()` を `&` で渡す。クレートを上げたら、`compare_analysis.fish` と golden で確かめる。
- ルールの正規表現は `regex` クレート。先読みと後方参照は使えない(現在のルールは使っていない)。
- 子プロセスの出力が閉じない(孫プロセスが出力を持ったまま残る)ときは、タイムアウトとして止める。
- Ctrl-C のテストは `/proc` を読むので Linux 専用。
- `tempfile` は本体でも使う(dev-dependency ではない)。
- `Cargo.lock` はコミットする(バイナリのクレートで、`cargo install --locked` に使う)。依存を上げたら、lock も一緒にコミットする。

## Python 版との関係(廃止済み)

- Python 版は廃止した。`tests/golden/` は、廃止時点の Python 版の出力で、**固定**として扱う(日常の作業では作り直さない)。`tools/dump_analysis.py` と `tools/dump_mutants.py` は、Python 版の最後のタグ側にあり、このリポジトリには無い。
- `tools/regen_golden.fish` と `tools/compare_*.fish` は、Python 版の最後のタグを checkout した clone を `MUTATE_DIR` に渡したときだけ動く。普段は使わない。
- テストが落ちたら、golden を作り直さず、Rust 側を直す(ルール 5)。Rust の書き方の方が自然なら、差として README に記録し、テストの側で明示する。
- 足りない形が見つかったら、`tests/fixtures/corpus/` に入力を足し、最後のタグの clone で `compare_*.fish` → `regen_golden.fish` の順に照合できる。golden は新しい入力の分だけが増えること。
- Python 版との意図的な違いは `README.md` に一覧がある。
