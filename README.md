# mutsh

[![MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![tests](https://github.com/t4k44/mutsh/actions/workflows/ci.yml/badge.svg)](https://github.com/t4k44/mutsh/actions/workflows/ci.yml)
![coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/t4k44/mutsh/main/badges/coverage.json)
![mutation](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/t4k44/mutsh/main/badges/mutation.json)

bash / fish スクリプト用のミューテーションテストランナー。

ミューテーションテストは、テストが「壊れたコードを見つけられるか」を確かめる手法です。コードに小さな変更(例: `&&` を `||` に、`return 1` を `return 0` に)を入れてもテストが通ってしまう場合、その部分のテストには不備があると判断します。

mutsh は、対象のスクリプト(bash / fish)に小さな変更(mutant)を入れて、テスト(bats / ftest)が失敗するかを確かめます。失敗しなければ、その変更はテストで検出できていません(survived)。

## 導入

要 Rust 1.90 以上。動作確認は Linux のみ。
Windows では libc::kill などを使うため動作しません。

```sh
cargo install --git https://github.com/t4k44/mutsh.git --locked
```

```sh
git clone https://github.com/t4k44/mutsh.git
cargo install --path . --locked
mutsh completion fish > ~/.config/fish/completions/mutsh.fish    # 補完(任意)
```

`cargo install ... --locked` は、`Cargo.lock` に記録されたバージョンで依存関係をインストールします。付けないと新しいバージョンに解決され、動作確認したバージョンと変わる場合があります(tree-sitter と文法クレートは、バージョンで解析結果が変わりうるため)。

実行には、テストランナー([`bats`](https://github.com/bats-core/bats-core)、または fish 用ランナー [`ftest`](https://github.com/t4k44/ftest))が必要。`--jq ops` には `jq`、構文チェックには `bash`(fish の対象なら `fish`)も必要。

## 使い方

```sh
mutsh list lifelog.sh                                   # mutant を作成(テストは実行しない)
mutsh run lifelog.sh tests/lifelog.bats                 # 実行し、killed / survived を数える
mutsh run lifelog.sh tests/lifelog.bats --strings all --jq ops
mutsh report                                            # 前回の結果を表示
mutsh ignore 41e52fb74c --reason "等価: 境界は見ない"   # 生き残りを「等価」として台帳に記録
```

### 実行例

```sh
mutsh run lifelog.sh tests/lifelog.bats
```

```sh
ベースライン(変更なし)を確認中...
baseline 2.2s / mutants 109 件を実行 (lang=bash, jobs=4, timeout=30s, abort=true, 引き継ぎ 0 件, stale 0 件)
k=109 s=0 u=0 t=0 ██████████████████████████████ 109/109 31s
mutants: 111  killed: 109  survived: 0  unviable: 0  timeout: 0  equivalent: 0  skipped: 2
score: 100.0%   (32.7s, baseline 2.15s)
mutant 1件あたり: 平均 1.1s / 中央値 1.06s / 最大 2.82s  (109 件, 計 120.0s)
結果: /path/to/lifelog.sh/tests/mutate-results.json
```

- 進捗の `k` / `s` / `u` / `t` は、killed / survived / unviable / timeout の件数。
- `引き継ぎ` は、`--rerun` や `--lines` で前回の結果から引き継いだ件数。`stale` は、前回の結果にあって今回は無くなった mutant(対象を書き換えて消えたもの)の件数。
- `skipped` は、`# mutate: skip` の pragma で除外した件数。score には含まれない。
- `unviable` は、変更後の対象が構文チェック(bash は `bash -n`、fish は `fish --no-execute`)を通らず、テストを回さなかった件数。score には含まれない。
- 変更のない元の対象が構文チェックを通らないときは、ベースラインの前に、終了コード 2 で止まる(全件が unviable になるため)。言語の判定が違うときは `--lang` で指定する。

### run のオプション

| オプション | 内容 |
|---|---|
| `-j, --jobs N` | 並列数(既定は CPU 数。ただし既定の上限は 4 で、指定すれば超えてもよい) |
| `--timeout SEC` | 1 mutant の上限秒。0 なら `max(30, ベースライン × 10)` |
| `--out PATH` | 結果 JSON(既定 `<root>/tests/mutate-results.json`) |
| `--ledger PATH` | 等価台帳(既定 `<root>/tests/.mutate-ignore.json`) |
| `-R, --rerun` | 前回 killed / timeout / unviable のものは引き継ぎ、survived と新しい mutant だけ回す |
| `--lines 100-150` / `--lines 42` | その行の mutant だけ回す。範囲の外は前回の結果を引き継ぐ |
| `--first-only` | 演算子ごとに最初の 1 か所だけ |
| `--strings data\|all` | 文字列の変異。`data` は URL・キー・書式など、`all` は echo / printf のメッセージも |
| `--jq ops` | jq プログラムの変異(jq 用の演算子) |
| `--rules PATH` | rules JSON を差し替える |
| `--no-pragma` | `# mutate: skip` を無視する |
| `--no-abort` | テストを最初の失敗で止めない |
| `--fail-under SCORE` | score がこれ未満なら終了コード 1 |
| `--slowest N` | 遅い mutant と、遅いテストの上位 N 件を表示 |
| `--runner auto\|bats\|ftest` | テストランナー。auto は `.bats` なら bats、それ以外は ftest |
| `--lang auto\|bash\|fish` | 言語。auto は、拡張子(`.fish` は fish、`.sh` / `.bash` は bash)で決め、決まらなければ 1 行目のシバン(`#!/usr/bin/env fish` など)で決める。どれでもなければ bash。シバンが bash / sh / fish 以外なら、警告して bash として扱う |
| `--root DIR` | プロジェクトのルート(既定は `.`)。対象とテストは、ここからの相対パスで記録される |

### report のオプション

`mutsh report [FILE] [--root DIR] [--quickfix] [--slowest N]`。`--quickfix` は neovim 用で、生き残りを `file:line:col: ...` の形で出す。

```sh
nvim -q <(mutsh report --quickfix)          # bash
nvim -q (mutsh report --quickfix | psub)    # fish
```

### 除外したい行(pragma)

ミューテーションテストの対象外とするコードをコメントで指定可能。

```sh
set x (math a + 1)   # mutate: skip 境界は見ない    ← この行を除外
# mutate: skip 理由                                 ← 次行のコードを除外(空行・コメントは飛ばす)

# mutate: skip-start 一時的に除外                   ← 除外開始
# mutate: skip-end                                  ← 除外終了
```

構文木の comment だけを見るので、文字列・here-doc・jq の中の `# mutate:` は pragma ではない。

### 終了コード

#### `run`:
- 0 = 完了
- 1 = `--fail-under` 未満
- 2 = エラー(ベースラインが通らない、ファイルが無い、元の対象が構文チェックを通らない、など)
- 130 = Ctrl-C で中断

その他のサブコマンドは、0 = 成功、2 = エラー。

## 結果と台帳

- 結果 JSON: `tests/mutate-results.json`。`report` と `--rerun` が読む。
- 等価台帳: `tests/.mutate-ignore.json`。`ignore` が書き、`run` が読む。台帳に載せた mutant は実行せず、score に含めない。
- mutant の ID(10 桁)は、対象のパスと、変更前後の行の内容から作る。行番号を含まないので、行がずれても同じ mutant を追跡できる。

## 開発

```sh
cargo test
cargo fmt --check && cargo clippy --all-targets
```

E2E と `run` の golden(期待出力との比較)テストには、`bats`・`fish`・`jq` が必要(無ければ飛ばす)。

作業の進め方・構成・設計上の決定は `AGENTS.md`、進捗状況は `docs/progress.md`、タスクは `docs/TODO.md`。

## ライセンス

MIT(`LICENSE.md`)。
