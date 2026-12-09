# TODO

最終更新: 2026-12-09。完了した項目は `docs/progress.md` に移す。

## 次にやる

(なし。公開後の予定は、下のバックログ)

## 未決事項(ユーザーの判断が要る)

## バックログ(いつでもよい。着手前にユーザーへ確認する)

- [ ] unviable の割合が高いとき(たとえば半分以上)に、警告を出す。言語の取り違え以外の原因(ルールが対象に合わない、など)で、ほとんどの mutant が構文チェックを通らない場合に気づけるように。
- [ ] `examples/dump_analysis.rs`、`examples/dump_mutants.rs` は、`LangChoice::pick`(シバンを見ない)を使っている。対象を読んでから `detect` を呼ぶようにすると、本体と判定がそろう。
- [ ] `run` 側の pragma の E2E: `--no-pragma` で skipped が 0 になる。対になっていない `skip-start` で終了コード 2・結果を書かない。list では確認済み。
- [ ] E2E と golden(run)が、bats・fish・jq が無いときに「飛ばして成功」になる。環境変数(例: `MUTSH_REQUIRE_E2E=1`)で、飛ばさず失敗にできるようにする。
- [-] 複製するディレクトリの除外(`exec::IGNORE`)を、オプションで足せるようにする。大きなプロジェクトで、複製に時間がかかる場合のため。
- [ ] fish の mutant は演算子・文の削除だけで、文字列と jq は対象外(Python 版も同じ)。fish の文字列の変異は、必要になったら。
- [ ] `report` の JSON 出力(`--json`)。他のツールから読むため。
- [ ] 公開後: `--runner fishtape` を足す(fishtape: jorgebucaran/fishtape)。bats / ftest と同じく、起動コマンドと「生き残り」の判定(終了コードと集計)を `backends.rs` に足す。fishtape の出力形式を確かめてから決める。
- [ ] `mutation-testing` スキル(ユーザーの Claude 用スキル)に、`mutsh` を追記する。
- [ ] README に、ミューテーションテストの数字の見方を書く(timeout は検出扱い。検出扱いにしないと 96.1%。既知の missed は `exec.rs:311` の 1 件で、構文チェック中に中断されたときだけ通る分岐)。
- [ ] coverage / mutation バッジの更新を、リリース手順か CI に入れる。今は `scripts/badges.fish` を手で回して、`badges/*.json` をコミットしている(全体で 20 分以上かかる)。

## 参考(決まっていること)

- 名前は `mutsh`。`rust-version` は 1.90。
- ~~Python 版との意図的な違いは `README.md`。~~ (Python版は公開していないため、移行完了により抹消)
- 設計上の決定は `AGENTS.md`。
