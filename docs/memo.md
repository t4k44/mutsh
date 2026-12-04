# Rust版への移行

手順の整理に入る前に、今回の依頼(Rust移行の検討と results.json の移動)をメモに残します。

## 1. 互換性の契約を固定する

Python版を正解として、次の3つを互換にします。互換にしておけば、既存の台帳(`.mutate-ignore.json`)と結果JSONをそのまま使えます。

- **mutant ID**: `sha1("\0".join([target, op, stripped, occ, nth]))[:10]` です。Rustなら `sha1` クレートで素直に書けます。
- **結果JSON**: `version: 1` のスキーマと、`(line, col, op)` のソート順。
- **ルールJSON**: `rules.json` と `rules-fish.json` をそのまま `serde` で読みます。正規表現は `^(query\+=|...)` や `^(1?>&2|>/dev/stderr)$` のような素直なものだけで、先読みや後方参照は見当たりません。Rustの `regex` クレートで足ります。

落とし穴が1つあります。Python版の `start`/`end` は文字単位の添字で、tree-sitterは日本語を含むとバイト位置を返します。Rustではバイト位置のまま `String` のスライスに使えるので内部は楽です。ただし JSON の `col` は文字単位(1始まり)のまま出す必要があります。ここだけ変換が要ります。

## 2. 手順(おすすめの順)

| 段階 | 内容 | 終わりの基準 |
|---|---|---|
| ~~A~~ | 骨組み: `cargo new`、clap(`--version`、`completion`)、serde で rules を読む | `mutate-rs --version` と rules の読み込みが通る |
| ~~B~~ | 解析: tree-sitter-bash / tree-sitter-fish、commentノードの判定、`# mutate: skip` | `list` の出力がPython版と一致 |
| C | 変異生成: `replace`、`delete_statement`、`--strings`、`--jq` | 全fixtureで `list` が一致 |
| D | 実行: WorkPool、bats/ftest、タイムアウト、並列 | `run` で結果JSONの killed/survived が一致 |
| E | ledger・`--rerun`・`--lines`・出力・`--slowest` | 中断→再開が動く |
| F | テスト移植・e2e・mutate自身の検証 | 下記 |

B と C の終わりの基準は、どちらも **`mutate list` の出力を2つの実装で `diff` すること** にしてください。fixture(`tiny`、`jqdemo`、`tiny_fish`)、`lifelog.sh`、`ftest.fish` で比べます。Python版を正解として、ID・行・列・op・original・mutated がすべて一致するまで直します。これがあれば、155件のテストを移し終える前から、本体の正しさを確認できます。

## 3. 見積りで気になる点

- **fish文法の品質**: Python版は `tree-sitter-language-pack` の fish を使っています。Rust側は crates.io の `tree-sitter-fish`(3.6.0、依存は `tree-sitter >=0.22.0`)になります。この2つが同じ文法のバージョンとは限りません。B段階で `list` を `diff` すると、commentノードの扱いも含めて差が出るので、ここが「1〜2日」の山です。bash側は `tree-sitter-bash 0.25.1` で、Python側と同じです。
- **jq_scan(自作スキャナ)の移植**: 見積り表では「ルールのJSONと変異生成」に入っていますが、`syntax.py` の `jq_scan` はまとまった量の手書きロジックです。C段階の最後に回し、`--jq ops` の fixture(`jqdemo`)で照合してください。
- **実行・判定**: Python版は `start_new_session` と `os.killpg` で孫プロセスごと止めています。Rustでは `std::os::unix::process::CommandExt::process_group(0)` と `libc::killpg`(または `nix`)で同じことをします。並列は、tokioを入れずに「スレッド + チャンネル(または rayon)」で足ります。WorkPool が1つ借りて1つ返す構造なので、`std::sync::mpsc` の取り合いで書けます。
- **テスト移植**: 155件を全部は移さず、2層に分けるのが現実的です。
  - Rustの `#[test]`: `mutants`(生成)、`backends`(`Passed: N` の判定)、`store`(summarize など)、`pragma` のような純粋な部分(unit)。
  - e2e: Python版の e2e 11本を、そのままシェルまたは `assert_cmd` で Rust のバイナリに向ける。

  Python版の `test_runner.py` は monkeypatch を多用していて、Rustにそのまま移せません。ここは件数を移すより、挙動を e2e に寄せた方が早いです。

## 4. 区切りと工数

6項目の合計(約10〜17日)は、練習を兼ねる前提なら妥当です。私は A〜C(解析と変異生成まで)を1つ目の区切りにすることを勧めます。`list` が一致した時点で「ミューテーションの核は Rust で動く」と言えます。公開するかどうか、名前を変えるかどうかの判断も、そこまで進めてからで間に合います。D 以降は実行まわりの作業で、Python版とやることが同じなので、気持ちの負担は軽くなります。
