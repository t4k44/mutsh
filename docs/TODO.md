# TODO

最終更新: 2026-12-05。完了した項目は `docs/progress.md` に移す。

## 次にやる(F 段階)

- [ ] **F1 Python 版のテストとの突き合わせ**
  - Python 版の 155 件(`tests/test_*.py`)を1件ずつ見て、Rust 側のテストで同じ仕様が確かめられているかの対応表を作る(`docs/python-test-mapping.md`)。
  - 手順: `uv run pytest --collect-only -q` で一覧を取る → Rust 側のテスト(単体・golden・E2E)と対応づける → 抜けている仕様にテストを足す。
  - 目的: 移行後に「Python 版でだけ守られていた仕様」が見つかるのを避ける。
- [ ] **F2 日常で使う形への仕上げ**
  - [ ] `README.md` の導入と使い方、Python 版からの移行手順を仕上げる(差し替え案は、この文書と同時に渡した `README.md`)。
  - [ ] `cargo install --path . --locked` で入れた `mutsh` で、`lifelog.sh` と ftest プロジェクトを一通り回す。
  - [ ] 補完の置き場所を確認する: `mutsh completion fish > ~/.config/fish/completions/mutsh.fish`。
  - [ ] ftest プロジェクトの `mutate.sh`(ラッパー)を `mutsh` に切り替える。
- [ ] **F3 Python 版の廃止の段取り**(F1 と F2 が終わってから)
  - [ ] 廃止の前に、Python 版のリポジトリに最後のタグを打つ(golden の出どころを残すため)。
  - [ ] 廃止後は `tools/regen_golden.fish` と `tools/compare_*.fish` が使えなくなる。golden は固定になることを、`AGENTS.md` に反映する。
  - [ ] `dump_analysis.py` / `dump_mutants.py` を、Python 版のタグの側に残す(Rust のリポジトリには持ち込まない)。

## 未決事項(ユーザーの判断が要る)

- [ ] **`Cargo.lock` を `.gitignore` から外してコミットするか**。バイナリのクレートでは、`cargo install --locked` と再現性のために、コミットするのが通常。いまの `.gitignore` は無視している。
- [ ] **`docs/TODO.md` をコミットするか**。いまの `.gitignore` は `docs/TODO.md` を無視している(このファイルもコミットされない)。ローカルの Claude Code だけで使うなら、このままでよい。別の環境からも見るなら、`.gitignore` から外す(または別の名前にする)。
- [ ] **公開するか**(crates.io への `cargo publish`)。2026-12-05 時点で、crates.io に `mutsh` という名前は無かった。公開するなら、README・ライセンス・`Cargo.toml` の `repository` / `license` / `keywords` を整える。
- [ ] **CI を置くか**。GitHub Actions で `cargo fmt --check` / `clippy` / `test`。E2E には bats・fish・jq の導入が要る。

## バックログ(いつでもよい。着手前にユーザーへ確認する)

- [ ] E2E と golden(run)が、bats・fish・jq が無いときに「飛ばして成功」になる。環境変数(例: `MUTSH_REQUIRE_E2E=1`)で、飛ばさず失敗にできるようにする。
- [ ] 複製するディレクトリの除外(`exec::IGNORE`)を、オプションで足せるようにする。大きなプロジェクトで、複製に時間がかかる場合のため。
- [ ] fish の mutant は演算子・文の削除だけで、文字列と jq は対象外(Python 版も同じ)。fish の文字列の変異は、必要になったら。
- [ ] `report` の JSON 出力(`--json`)。他のツールから読むため。
- [ ] `mutation-testing` スキル(ユーザーの Claude 用スキル)に、`mutsh` を追記する。

## 参考(決まっていること)

- 名前は `mutsh`。`rust-version` は 1.90。
- Python 版との意図的な違いは `README.md`。設計上の決定は `AGENTS.md`。
