# AGENTS.md

mutsh の作業をするエージェント(Claude Code など)向けのガイド。

- 使い方(人向け): `README.md`
- 進み具合と確認の記録: `docs/progress.md`
- これからやること・未決事項: `docs/TODO.md`

作業の前に、この3つを読むこと。

## これは何か

bash / fish スクリプト用のミューテーションテストツール(Rust 製の CLI)。

- 対象のスクリプトに小さな変更(mutant)を入れ、テスト(bats / ftest)が失敗するかを見る。失敗しなければ、そのテストは変更を検出できていない(survived)。
- 変更の種類(演算子など)は、コードではなく `rules/*.json` のデータで持つ。
- 移行計画の A〜F 段階が完了。

## 作業のルール

1. **日本語で書く**。コメント・doc・README・コミットメッセージ・ユーザーへの返答。識別子は英語。
2. **シェルのコマンドは fish の構文で書く**(ユーザーのシェルは fish)。`export X=1`、`$(...)`、`<(...)` などの bash の書き方を渡さない。リポジトリのスクリプトも fish(`tools/*.fish`、`scripts/*.fish`)。
3. **区切りごとに緑にする**。`cargo fmt --check`、`cargo clippy --all-targets`、`cargo test` のすべてが通り、警告が 0。
4. **方針が分かれる点は、決める前にユーザーへ短く質問する**
5. **区切りごとに記録する**。`docs/progress.md` に追記し、`docs/TODO.md` を更新する(完了した項目は progress へ移す)。
6. **実プロジェクトで試すときは、先に `cargo build --release` してから `target/release/mutsh` を使う**。
7. 外に影響する操作(`cargo publish`、`git push`、`jj git push`、`scripts/release.fish`)は、頼まれたときだけ行う。
8. `docs/memo.md` はユーザーの個人メモ(`.gitignore` 済み)。読み書きしない。
9. **golden を黙って作り直して通さない**。`tests/golden/` は、廃止した Python 版の出力で、固定の正解。テストが落ちたら、まず原因を調べる。Rust 側の誤りなら直す。仕様として変えるなら、ユーザーに確認する。
10. **バージョン管理は jj**(git と colocated)。コミットは `jj commit -m ...`、push は `jj git push --bookmark main`。`git commit`・`git add` は使わない(作業コピーの変更は jj が自動で取り込む)。タグだけは `jj tag set vX.Y.Z -r @-` で打ち、`git push origin refs/tags/vX.Y.Z` で 1 つだけ送る(`jj git push` はタグを送らない)。

## コマンド(fish)

```fish
cargo build --release
cargo test
cargo fmt --check; and cargo clippy --all-targets
# CI と同じ検査(fmt・clippy・test)。リリースの前に通す(release.fish の中でも呼ばれる)
fish scripts/check.fish

# テストの件数と行数を、docs/progress.md の stats:begin 〜 stats:end の間に書く(この間は手で書き換えない)
# E2E が飛ばされていると(bats・fish・jq が無いと「skip:」と出して成功扱いになる)、警告が出る
fish scripts/stats.fish --write
# 書き込まずに、標準出力へ出すだけ
fish scripts/stats.fish

# 動かしてみる
cargo run -- list FILE --strings all --jq ops
cargo run --example dump_analysis -- FILE          # 構文解析の結果(JSON)
cargo run --example dump_mutants -- FILE --all-combos

# ミューテーションテスト(mutsh 自身)。設定は .cargo/mutants.toml(nextest、timeout_multiplier、exclude_re)
# 普段: 変更分だけ
git diff HEAD > /tmp/mutsh.diff; and cargo mutants --in-diff /tmp/mutsh.diff
# ファイルを絞って、全部のテストで回す(メモリは cgroup で制限する)
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0 cargo mutants -f src/FILE.rs -j 2
# 速く回したいとき: 単体テストだけ(E2E でしか守っていない部分は missed に見える)
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0 cargo mutants -f src/FILE.rs -j 2 --timeout 8 -- --lib
# 全体(20 分以上かかる)と、バッジ(badges/*.json)の更新。リリース前などに回す
fish scripts/badges.fish

# リリース(jj)。バージョンを上げ、check.fish を通し、main とタグ(v 付き)を push する。push の前に [y/N] で確認する
fish scripts/release.fish -p        # パッチ(0.1.2 -> 0.1.3)。-m はマイナー(0.2.0)、-M はメジャー(1.0.0)、VERSION は直接指定
fish scripts/release.fish -m -n     # 上げるバージョンを表示するだけ(何も変えない)
```

## 構成

`src/lib.rs` に処理を置き、`src/main.rs` は薄く保つ(統合テストと `examples/` から使うため)。

| ファイル | 役割 |
|---|---|
| `cli.rs` | clap の定義(`list` / `run` / `report` / `ignore` / `completion`)。既定のパス `RESULTS` / `LEDGER` |
| `lang.rs` | 言語(bash / fish)の選択(`--lang` > 拡張子 > シバン > bash)、構文チェックのコマンド、埋め込みルール |
| `rules.rs` | rules JSON の読み込み(`rules/rules.json`、`rules/rules-fish.json` は埋め込み) |
| `syntax.rs` | tree-sitter での解析(bash: コメント・文字列・jq / fish: コメント)、`jq_scan` |
| `mutants.rs` | mutant の生成、pragma(`# mutate: skip`)、ID、照合用の JSON 出力 |
| `plan.rs` | `run` の振り分け(台帳 > pragma > 前回の結果の引き継ぎ > 実行)、`--lines` の範囲 |
| `backends.rs` | テストランナー(bats / ftest)の起動コマンドと、生き残りの判定 |
| `exec.rs` | 子プロセスの実行(タイムアウト・中断)、作業ディレクトリの複製、mutant の並列実行 |
| `store.rs` | 結果 JSON・台帳の型と読み書き、集計(score など) |
| `report.rs` | 結果の表示、`--quickfix`、`--slowest` |
| `project.rs` | root からの相対パス |
| `examples/` | `dump_analysis`、`dump_mutants`(構文解析・mutant の確認用) |

## 設計上の決定

- **位置はバイト単位**(内部)。結果 JSON の `col` だけ文字単位(1 始まり)。日本語を含む行で食い違わないように、変換は `syntax::byte_to_char` と `mutants` の `col` に集めてある。
- **mutant の ID** は `sha1(target \0 op \0 元の行 \0 行内の出現順 \0 同じ行が何回目か)` の先頭 10 桁。`target` は root からの相対パス(シンボリックリンクを解決した後)。行番号を含まないので、行がずれても同じ mutant を追える。
- **既定の置き場所**は root からの `tests/mutate-results.json` と `tests/.mutate-ignore.json`。
- **並列実行**は tokio を使わず、スレッド + `mpsc`。ワーカーごとにプロジェクトの複製(`w0`、`w1`…)を持つ。
- **子プロセス**は `process_group(0)` で新しいプロセスグループにして、タイムアウトと Ctrl-C のときは `killpg(SIGKILL)` で孫ごと止める。stdin は閉じる。
- **Ctrl-C**は `ctrlc` でフラグを立て、実行中のテストを止め、そこまでの結果を書いて終了コード 130。2 回目で即終了。
- **生き残りの判定**: bats は終了コード 0。ftest は終了コード 0 かつ、集計行 `Passed: N, Failed: 0` の N がベースラインと一致(途中で `exit 0` したものを検出するため)。
- **unviable**: `bash -n` / `fish --no-execute` が失敗、または jq の mutant で jq のコンパイルが終了コード 3。テストは回さない。
- **言語の決め方**: `--lang` の指定 > 拡張子(`.fish` は fish、`.sh` / `.bash` は bash)> 1 行目のシバン(`env` とそのオプションは読み飛ばす)> bash。シバンを見るのは、拡張子で決まらないファイル(`PATH` に置く実行ファイルなど)だけ。bash / sh / fish 以外のシバンは、警告して bash にする。`LangChoice::pick(target)` はシバンを見ない(テキストを持たない呼び出し用)ので、対象を読めるなら `detect(target, 1 行目)` を使う。
- **元の対象の構文チェック**: `run` は、ベースラインの前に、変更のない対象を構文チェックにかける。通らなければ終了コード 2 で止める(言語の取り違えがあると、全 mutant が unviable になり、無言で空回りするため)。
- **score** = (killed + timeout) / (killed + timeout + survived)。unviable・equivalent・skipped は含めない。
- **タイムアウト**: ベースラインは 120 秒、mutant は `max(30, ベースライン × 10)` 秒(`--timeout` で上書き)。
- **Unix 前提**(プロセスグループ、シンボリックリンク、パーミッション)。

## テスト

| 層 | 場所 | 何を確かめるか |
|---|---|---|
| 単体 | `src/*.rs` の `#[cfg(test)]` | 各モジュールの仕様 |
| golden(解析) | `tests/analysis_golden.rs` | 構文解析の結果が golden と一致 |
| golden(mutant) | `tests/mutants_golden.rs` | 15 入力 × 7 オプションで mutant の全項目が一致 |
| golden(list) | `tests/list_golden.rs` | `list` の表示が一致 |
| golden(run) | `tests/run_golden.rs` | `run` の mutant ごとの status が一致(bats・fish・jq が要る) |
| golden(report) | `tests/report_golden.rs` | 結果 JSON・台帳・quickfix の形が golden と一致 |
| E2E | `tests/run_e2e.rs`、`tests/cli.rs` | 終了コード、結果 JSON、台帳・再開・行範囲、Ctrl-C、疑似端末(pty)での進捗と色 など |

- 入力は `tests/fixtures/corpus/`(解析・mutant・list)と `tests/fixtures/run/`(run)。正解は `tests/golden/`。
- **bats・fish・jq が PATH に無いと、E2E と golden(run)は「skip:」と出して成功扱いになる**。全部走ったかは `-- --nocapture` で確認する。

## 落とし穴

- Edition 2024 では **`gen` が予約語**。変数名・フィールド名に使えない(`generate` などにする)。
- `tree-sitter` 0.27 は Rust 1.90 以上。`rust-version = "1.90"`。`std::io::pipe`(1.87 以上)も使っている。
- `tree-sitter-fish` 3.x は古い形のバインディングで、`tree_sitter_fish::language()` を `&` で渡す。クレートを上げたら、golden で確かめる。
- ルールの正規表現は `regex` クレート。先読みと後方参照は使えない(現在のルールは使っていない)。
- 子プロセスの出力が閉じない(孫プロセスが出力を持ったまま残る)ときは、タイムアウトとして止める。
- Ctrl-C のテストは `/proc` を読むので Linux 専用。
- `tempfile` は本体でも使う(dev-dependency ではない)。
- `cargo mutants` の全体の結果で、既知の missed は `exec.rs:311` の 1 件(構文チェック中の中断。タイミング依存)。`default_jobs` と `supports_abort` は、環境依存で等価なので、`.cargo/mutants.toml` の `exclude_re` で外してある。
- cargo-mutants を `-- --lib` で回すと、E2E や golden でしか守っていない部分が missed に見える(`bats_help`、`parse_timing` など)。気になる mutant は、`-F` で絞って、`--lib` なしで回す。
- `Cargo.lock` はコミットする(バイナリのクレートで、`cargo install --locked` に使う)。依存を上げたら、lock も一緒にコミットする。
