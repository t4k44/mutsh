//! Python 版が書いた結果 JSON・台帳と、`mutate report --quickfix` の出力を正解として、
//! Rust 版が読める・同じ形で書ける・同じ表示になることを確かめる(形式の互換は必須ではないが、いまは同じ)。
//!
//! 正解は `tests/golden/report/tiny.{results.json,quickfix.txt,ledger.json}`(`tools/regen_golden.fish` が Python 版から作る)。

use std::fs;
use std::process::Command;

use mutsh::{report, store};

mod common;
use common::tests_dir;

fn golden(name: &str) -> std::path::PathBuf {
    tests_dir().join("golden/report").join(name)
}

fn mutsh(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mutsh")).args(args).output().unwrap()
}

#[test]
fn a_python_results_file_is_readable_and_rewrites_byte_for_byte() {
    let text = fs::read_to_string(golden("tiny.results.json")).unwrap();
    let data = store::load_results(&golden("tiny.results.json")).unwrap().unwrap();
    assert_eq!((data.target.as_str(), data.mutants.len()), ("tiny.sh", 9));
    assert_eq!(
        serde_json::to_string_pretty(&data).unwrap() + "\n",
        text,
        "キーの並び・数値・日本語の書き方が Python 版と違います"
    );
}

#[test]
fn quickfix_matches_the_python_version() {
    let want = fs::read_to_string(golden("tiny.quickfix.txt")).unwrap();
    let data = store::load_results(&golden("tiny.results.json")).unwrap().unwrap();
    let got: String = report::quickfix_lines(&data).iter().map(|l| format!("{l}\n")).collect();
    assert_eq!(got, want);

    let o = mutsh(&["report", golden("tiny.results.json").to_str().unwrap(), "--quickfix"]);
    assert!(o.status.success());
    assert_eq!(String::from_utf8(o.stdout).unwrap(), want);
}

#[test]
fn ignore_writes_the_same_ledger_as_the_python_version() {
    let want = fs::read_to_string(golden("tiny.ledger.json")).unwrap();
    let ledger = store::load_ledger(&golden("tiny.ledger.json")).unwrap();
    assert_eq!(
        serde_json::to_string_pretty(&ledger).unwrap() + "\n",
        want,
        "Python 版の台帳を、そのまま書き戻せる"
    );

    // 同じ入力(最初の survived、同じ理由)で ignore すると、同じファイルになる
    let results = store::load_results(&golden("tiny.results.json")).unwrap().unwrap();
    let id = &results
        .mutants
        .iter()
        .find(|m| m.status == store::Status::Survived)
        .unwrap()
        .id;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("ledger.json");
    let o = mutsh(&[
        "ignore",
        id,
        "--reason",
        "等価:境界は見ない",
        "--results",
        golden("tiny.results.json").to_str().unwrap(),
        "--ledger",
        out.to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read_to_string(&out).unwrap(), want);
}

#[test]
fn the_python_ledger_is_honored_by_plan() {
    use mutsh::mutants::Mutant;
    let ledger = store::load_ledger(&golden("tiny.ledger.json")).unwrap();
    let id = ledger.equivalent[0].id.clone();
    let m = Mutant {
        id: id.clone(),
        line: 8,
        col: 17,
        op: "and_to_or".into(),
        original: "a".into(),
        mutated: "b".into(),
        start: 0,
        end: 1,
        repl: "b".into(),
        skip: None,
        jq: None,
    };
    let p = mutsh::plan::plan(&[m], &ledger, None, false, None);
    assert!(p.todo.is_empty());
    assert_eq!(
        (p.records[0].id.as_str(), p.records[0].status),
        (id.as_str(), store::Status::Equivalent)
    );
    assert_eq!(p.records[0].note.as_deref(), Some("等価:境界は見ない"));
}
