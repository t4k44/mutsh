# 進捗状況

最終更新: 2026-12-07 / 対象バージョン: 0.1.1

Python 版 `mutate`(0.3.1)を Rust(`mutsh`)に移行している。計画は A〜F の 6 段階で、すべて完了。2026-12-06 に GitHub で公開した(v0.1.1)。これからやることは `docs/TODO.md`。

| 段階 | 内容 | 状態 | 確かめたこと |
|---|---|---|---|
| A | CLI(clap・`--version`・`completion`)、rules JSON の読み込み | 完了 | 単体テスト + CLI テスト |
| B | tree-sitter での解析(bash: コメント・文字列・jq / fish: コメント) | 完了 | 13 入力で Python 版と一致 |
| C | 変異の生成と `list` | 完了 | 13 入力 × 7 オプションで全項目が一致。`list` の表示もバイト一致 |
| D | 実行と判定(`run`) | 完了 | 6 組み合わせで mutant ごとの status が一致 |
| E | 台帳・再開・出力(`ignore` / `--rerun` / `--lines` / `report`) | 完了 | Python 版の結果 JSON・台帳・quickfix と互換 |
| F | 突き合わせ・仕上げ | 完了 | F1: Python 版 157 件との対応表を作り、足りない形を補った。F2: `cargo install` した `mutsh` で実プロジェクトを通した。F3: Python 版を廃止 |
| G | 公開 | 完了 | 2026-12-06 に GitHub で公開、タグ v0.1.1(下の「G: 公開」) |

## 現在の数字

<!-- stats:begin (scripts/stats.fish --write で更新する。手では書き換えない) -->
- テスト 181 件(2026-12-09 時点): unit 126 / analysis_golden 1 / cli 19 / list_golden 1 / mutants_golden 1 / report_golden 4 / run_e2e 28 / run_golden 1
- 行数: `src/` 5218、`tests/` 1617
<!-- stats:end -->
- 上のテストはすべて通る(落ちているときは、`stats.fish` が数えない)。
- `cargo fmt --check`、`cargo clippy --all-targets` も通る(警告 0)。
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
- `uv run pytest --collect-only -q` で 157 件(TODO の 155 件は誤り。jqdemo のモードが 5 つ)。Rust 側の単体テスト・E2E・golden の入力と、1 件ずつ対応づけた。結果は、対応済み 143 / 追加しない 10(bats との共通経路、定数でテストしにくいもの、など。理由を確認した)/ 不要 4(Python 固有)。対応表は、Python 版が非公開なので、リポジトリには残していない。
- corpus に `jq_strings_edge.sh`(jq プログラムの検出 19 行、文字列の種類 6 行)と `pragma_fish.fish` を足し、Python 版と照合した。差は無く、golden は新しい入力の分だけが増えた(`>& 2`、連結、`>out.txt`、fish の関数内 pragma を含む)。
- テストを 3 件足した: `slow_tests` が結果に入ること(E2E)、`--rerun` でテストを足すと生き残りが検出されること(E2E)、`timing_stats` の丸め(store)。
- Python 版との差は見つからなかった。疑っていた `find_all` の重なりと `>& 2` の扱いも、Rust 側は Python 版と同じだった。

### F2: 日常で使う形への仕上げ
- README に実行例と導入(`cargo install --git ... --locked`)を足した。
- `cargo install` で入れた `mutsh` で、`lifelog.sh`(109 件、score 100.0%)と ftest プロジェクト(75 件、score 100.0%)を通した。ftest プロジェクトの `mutate.sh` は `mutsh` に切り替えた。
- fish の補完は `mutsh completion fish > ~/.config/fish/completions/mutsh.fish`。

### F3: Python 版の廃止
- Python 版は(非公開のまま)廃止した。`tests/golden/` は、廃止時点の Python 版の出力で、固定として扱う。
- `AGENTS.md` と `README.md` から、Python 版に関する記述を外した。

### 公開と CI(決定)
- crates.io への公開は当面考えない。GitHub で公開する(`cargo install --git ... --locked`)。
- ftest(https://github.com/t4k44/ftest)は、先に公開した(README が fish 用ランナーとしてリンクしているため)。
- `Cargo.toml` に `license`(MIT)・`repository`・`keywords`・`categories` を足した。
- CI(GitHub Actions)は設置・稼働済み。`cargo fmt --check` / `clippy -D warnings` / `test --locked`。fish・jq・bats(1.14.0)を入れ、`MUTSH_REQUIRE_E2E` で E2E を飛ばさない。

### G: 公開
- GitHub で公開した(https://github.com/t4k44/mutsh)。バージョンは 0.1.1 で、タグ `v0.1.1` を push した。入れ方は `cargo install --git https://github.com/t4k44/mutsh.git --locked`(`--tag v0.1.1` で版を固定できる)。
- 公開前の確認として、個人のパス・トークン・個人メモ(`docs/memo.md`)が、ソースと履歴に入っていないことを見た。
- README に、CI のバッジとミューテーションテストの説明を足した。
- README に、coverage と mutation のバッジを足した(shields.io の endpoint バッジ。`badges/coverage.json` と `badges/mutation.json` を、`scripts/badges.fish` で更新する。下の「全体のミューテーションテストとバッジ」)。
- 公開後の予定: `--runner fishtape`(`docs/TODO.md` のバックログ)。

### Rust 側のミューテーションテスト(cargo-mutants)
- `cargo mutants -f src/FILE.rs -j 2 --timeout 8 -- --lib`(単体テストだけ)。メモリは `systemd-run --user --scope -p MemoryMax=6G` で制限した。

| ファイル | mutants | caught | unviable | timeout | missed |
|---|---|---|---|---|---|
| plan.rs | 23 | 21 | 2 | 0 | 0 |
| report.rs | 27 | 24 | 3 | 0 | 0 |
| mutants.rs | 110 | 101 | 5 | 3 | 1 |
| syntax.rs | 148 | 122 | 10 | 13 | 3 |
| store.rs | 43 | 35 | 8 | 0 | 0 |
| backends.rs | 48 | 40 | 4 | 0 | 4 |
| exec.rs | 52 | 41 | 7 | 2 | 2 |

- 最初の結果から、単体テストを 4 件足した(`store` の読めないパス、`syntax` の補間の外の括弧、`backends` の `supports_abort`、`exec` の `which` と jq の範囲)。
- 残った missed 10 件の内訳:
  - `--lib` では見えないが、全部のテストなら捕まる(確認済み): `mutants.rs:99`(Display)、`backends.rs` の `bats_help` ×2 と `parse_timing`、`syntax.rs:134`。
  - 等価: `syntax.rs:203`(`idx` は常に 1 以上)、`syntax.rs:185`(raw_string は常に引用符を 2 つ含む。可能性が高い)、`exec.rs:77:70`(`unwrap_or(-1)` には届かない)。
  - テストしにくい: `exec.rs:311`(構文チェックは数ミリ秒で終わり、中断を挟めない)、`backends.rs` の `supports_abort`(外側。今の bats では `true` で正しい)。
- timeout は、位置が進まなくなって固まる mutant(hang で検出できている)。
- 上の表は `--lib` だけの結果。その後の全体の結果は、下の「全体のミューテーションテストとバッジ」(missed は `exec.rs:311` の 1 件だけ)。

### 全体のミューテーションテストとバッジ(2026-12-07)
- 単体テストだけ(`-- --lib`)ではなく、全部のテストで `cargo mutants` を回した。初回は 529 件で、19 missed / 448 caught / 48 unviable / 14 timeout、66 分。missed 19 件のうち 11 件は `main.rs`(CLI 層)に集中していた(進捗の件数表示、色、`finish_write`、`--fail-under` の境界など。進捗バーは端末でしか出ないので、pipe で回す E2E では見えなかった)。
- missed を減らすために足したテスト:
  - `tests/cli.rs`: `/dev/full` に書けないとき、終了コード 2 と `error:`(`finish_write`)。
  - `tests/run_e2e.rs`: 先頭の行の `abort=` / `timeout=`(`--timeout`、既定の下限 30 秒、`--no-abort`)。遅いベースラインでの既定の timeout(ベースライン × 10)。`--fail-under` の境界(score がちょうど最小値なら通る)。疑似端末(`libc::openpty`)での進捗の件数(k / s / u / t)と、`report` の色(`NO_COLOR` あり・なし)。
  - 単体: `exit_of`(シグナルは負の数、停止は -1)、空の jq プログラム `jq '' f`。
- `syntax.rs` の jq プログラム検出のガードを、`saturating_sub` と `end >= start` に書き換えた(等価な変異をなくすため。空のプログラムは残り、長さ 0 の壊れたノードは捨てる、という元の挙動は変えていない)。
- `.cargo/mutants.toml`: `test_tool = "nextest"`、`timeout_multiplier = 3`、`exclude_re`(`default_jobs`、`supports_abort`。どちらも環境依存で、テストでは区別できない)。nextest は `cargo test` より 1 回あたり約 3 秒速い(24.8 秒と 21.8 秒)。timeout の mutant が全体の約 3 分の 1 の時間を使っていた(14 件 × 94 秒)ので、自動の timeout を 94 秒から 50 秒に縮めた。
- 再実行の結果: 513 件で、1 missed / 447 caught / 48 unviable / 17 timeout、24 分(66 分から短縮)。missed は `exec.rs:311` の 1 件だけ(構文チェックは数ミリ秒で終わり、その最中に中断を挟めない。タイミング依存)。
- バッジの数字は、coverage が行カバレッジ 98%(`cargo-llvm-cov`)、mutation が 99%。mutation は `(caught + timeout) / (caught + timeout + missed)` = 99.8% の切り捨て。timeout を検出扱いにしないと 96.1%(`447 / 465`)。
- `scripts/badges.fish`: `cargo llvm-cov` と `cargo mutants` を回し、`badges/coverage.json` と `badges/mutation.json`(shields.io の endpoint 形式)を書く。全体で 20 分以上かかるので、リリース前などに手で回す。普段の確認は、変更分だけに絞る(`cargo mutants --in-diff`)。

### 言語のシバン判定と、元の対象の構文チェック(2026-12-09)
- きっかけ(ユーザーの環境): 拡張子なしの fish スクリプト(`jj-release`、シバン `#!/usr/bin/env fish`)に `mutsh run jj-release tests/` を実行したところ、auto が bash と判定し(`.fish` のときだけ fish だった)、54 件すべてが `bash -n` を通らず unviable になった。killed 0 / survived 0 で、テストは 1 件も回らなかった。ベースラインはテストしか確かめないので、気づけなかった。
- 言語の決め方を、`--lang` > 拡張子(`.fish` / `.sh` / `.bash`)> 1 行目のシバン > bash にした(`lang::LangChoice::detect`)。シバンは `env` とそのオプション(`-S`、`-i`、`-u NAME`、`NAME=値`)を読み飛ばして、コマンド名の末尾で決める。bash / sh / fish 以外(zsh、python3 など)は、警告して bash にする。拡張子で決まるファイルは、シバンを見ない(`.sh` に fish のシバン → bash)。
- `LangChoice::pick(target)` は、シバンを見ないまま残した(テキストを持たない呼び出し用。`tests/*_golden.rs` と `examples/` が使っているので、golden は触っていない)。`main.rs` は、対象を読んでから `detect` を呼ぶ(`generate` が `Generated { rel, text, mutants, picked }` を返す)。
- `run` は、ベースラインの前に、変更のない対象を構文チェックにかける(`exec::check_target_syntax`)。通らなければ、チェックの出力の末尾と「言語の判定が違うか、構文エラーがある(判定の根拠: …)。`--lang` で指定できる」を出して、終了コード 2 で止まる。テストは回さず、結果も書かない。
- 実行の先頭行に `lang=bash|fish` を足した(誤判定に気づけるように)。
- テスト: 単体(`lang.rs` のシバン解析・優先順位・警告、`exec.rs` の `check_target_syntax`)、`tests/cli.rs`(list のシバン判定と警告)、`tests/run_e2e.rs`(構文チェックで止まる、`--lang` で直る、拡張子なしの fish を ftest で実行)。新しい統合テスト 5 件は、修正前のコードでは落ちることを確認した。
- 未対応(TODO のバックログ): unviable の割合が高いときの警告。

## Python 版側の変更

- `mutate` 0.3.1: 結果 JSON と台帳の既定の置き場所を、root 直下から `tests/` へ移した(`tests/mutate-results.json`、`tests/.mutate-ignore.json`)。`report` と `ignore` に `--root` を追加。
- `tools/dump_analysis.py`、`tools/dump_mutants.py` を追加(Rust 版との照合用)。

## 方針の決定(ユーザー)

- 名前は `mutsh`。
- Python 版の出力を正解に照合するが、微妙な差は気にせず、Rust で自然な実装を優先する。
- 結果 JSON と台帳は Python 版の形にこだわらなくてよい(実際は同じ形のまま)。台帳は手修正でもよい。
- Python 版は ftest プロジェクトくらいでしか使っていない。

## 起きたことと対処(次に気をつけること)

- 拡張子なしの fish スクリプトが bash と判定され、全 mutant が unviable になった(結果は killed 0 / survived 0 で、何も確かめていなかった)→ シバンでも判定し、`run` の最初に元の対象の構文チェックを通すようにした。ベースラインがテストだけを確かめていたので、「対象の構文チェック」が抜けていた。

- `compare_analysis.fish` が、両方の実行が失敗したときに「same」と出していた → 終了コードを見て、`ERROR` / `MISSING` と出すように修正。
- Ctrl-C のテストで、別のプロセスの引数に数字が含まれて誤検出した → 引数の完全一致で探すように修正。
- ユーザー環境で、古いバイナリのまま動かしてテストが部分的に落ちた → 先に `cargo build --release` する(`AGENTS.md` のルール 6)。
- Edition 2024 で `gen` が予約語だった → フィールド名を `generate` などに変更。
- `tree-sitter` 0.27 が Rust 1.90 を要求 → `rust-version = "1.90"`。
- cargo-mutants の自動の timeout が長く、無限ループ系の mutant(14 件)だけで全体の約 3 分の 1(約 22 分)を使っていた → `.cargo/mutants.toml` の `timeout_multiplier` で縮めた。
- 進捗の件数と色は、端末でしか出ないので、pipe で回す E2E では確かめられず、cargo-mutants の missed として見つかった → 疑似端末(`openpty`)で動かすテストを足した。
