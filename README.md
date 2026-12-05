# mutsh

bash / fish スクリプト用のミューテーションテスト。

対象のスクリプトに小さな変更(mutant)を入れて、テスト(bats / ftest)が失敗するかを確かめる。失敗しなければ、そのテストは変更を検出できていない(survived)。Python 版 `mutate` の Rust 版。

## 導入

Rust 1.90 以上が要る。

```fish
cargo install --path . --locked
mutsh completion fish > ~/.config/fish/completions/mutsh.fish    # 補完(任意)
```

実行には、テストランナー(`bats`、または fish 用の `ftest`)が要る。`--jq ops` には `jq` も要る。

## 使い方

```fish
mutsh list lifelog.sh                                   # mutant を作るだけ(テストは回さない)
mutsh run lifelog.sh tests/lifelog.bats                 # 回して、killed / survived を数える
mutsh run lifelog.sh tests/lifelog.bats --strings all --jq ops
mutsh report                                            # 前回の結果を表示
mutsh ignore 41e52fb74c --reason "等価: 境界は見ない"   # 生き残りを「等価」として台帳に記録
```

### run のオプション

| オプション | 内容 |
|---|---|
| `-j, --jobs N` | 並列数(既定は CPU 数、最大 4) |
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
| `--lang auto\|bash\|fish` | 言語。auto は `.fish` なら fish |
| `--root DIR` | プロジェクトのルート(既定は `.`)。対象とテストは、ここからの相対パスで記録される |

### report のオプション

`mutsh report [FILE] [--root DIR] [--quickfix] [--slowest N]`。`--quickfix` は neovim 用で、生き残りを `file:line:col: ...` の形で出す。

```fish
nvim -q (mutsh report --quickfix | psub)
```

### 除外したい行(pragma)

```bash
x=$(( a + 1 ))   # mutate: skip 境界は見ない     ← この行
# mutate: skip 理由                              ← 次のコードの行(空行・コメントは飛ばす)
# mutate: skip-start 一時的に除外 〜 # mutate: skip-end   ← 間の全行
```

構文木の comment だけを見るので、文字列・here-doc・jq の中の `# mutate:` は pragma ではない。

### 終了コード

`run`: 0 = 完了 / 1 = `--fail-under` 未満 / 2 = エラー(ベースラインが通らない、ファイルが無い、など)/ 130 = Ctrl-C で中断。そのほかのコマンド: 0 または 2。

## 結果と台帳

- 結果 JSON: `tests/mutate-results.json`。`report` と `--rerun` が読む。
- 等価台帳: `tests/.mutate-ignore.json`。`ignore` が書き、`run` が読む。台帳に載せた mutant は実行せず、score に含めない。
- どちらも Python 版 `mutate` と同じ形。Python 版が書いたファイルを、そのまま使える。
- mutant の ID(10 桁)は、対象のパスと、変更前後の行の内容から作る。行番号を含まないので、行がずれても同じ mutant を追える。

## Python 版と意図的に違う点

- **CRLF**: 元のまま保つ(行末の `\r` は改行の一部)。Python 版は読むときに LF へ変換する。
- **空白**: `\x1c`〜`\x1f` は、Python の `strip()` では空白、こちらでは空白ではない。
- **jq の数**: i64 に収まらない数と、ASCII 以外の数字は対象にしない(Python 版は任意精度で、Unicode の数字も数える)。
- **root の外の対象**: Python 版は traceback、こちらはエラーメッセージ(終了コード 2)。
- **`mutsh list | head`**: 読み手が先に閉じても、静かに終わる。
- **テストの stdin** は閉じる(Python 版は端末を引き継いでいた)。出力が UTF-8 でなくても、置き換えて読む。
- **Ctrl-C**: 実行中のテストを孫プロセスごと止めて、そこまでの結果を書き、終了コード 130。2 回目で即終了。
- **対象がシンボリックリンク**のとき、リンクを外して書く(Python 版はリンク先を書き換える)。FIFO・ソケットは複製しない。
- **`--lines`**: 不正な範囲(`0`、`5-3`、数字でないもの)はエラー。
- **表示**: `report` の表は rich ではなく、素のテキスト(端末なら diff に色が付き、`NO_COLOR` で止まる)。
- **構文チェック**(`bash -n` / `fish --no-execute`)には 30 秒の上限がある。

## 開発

```fish
cargo test
cargo fmt --check; and cargo clippy --all-targets
```

テストは Python 版の出力を正解(`tests/golden/`)にして照合している。E2E と `run` の golden には、`bats`・`fish`・`jq` が要る(無ければ飛ばす)。

作業の進め方・構成・設計上の決定は `AGENTS.md`、進み具合は `docs/progress.md`、これからやることは `docs/TODO.md`。
