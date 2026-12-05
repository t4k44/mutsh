//! `mutsh run` の結果(mutant ごとの status)が、Python 版の `mutate run` と同じかを確かめる。
//!
//! 組み合わせは `tests/golden/run/cases.txt`、入力は `tests/fixtures/run/<名前>/`、正解は
//! `tests/golden/run/<名前>.<ラベル>.json`(ID -> status。`tools/regen_golden.fish` が Python 版から作る)。
//! bats・fish・jq が要る(無ければ飛ばす)。

use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

mod common;
use common::{copy_dir, missing, tests_dir};

#[test]
fn run_statuses_match_the_python_version() {
    if missing(&["bats", "fish", "jq"]) {
        return;
    }
    let tests = tests_dir();
    let cases = fs::read_to_string(tests.join("golden/run/cases.txt")).unwrap();
    let mut n = 0;
    for line in cases
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
    {
        let mut cols = line.split_whitespace();
        let (fixture, label) = (cols.next().unwrap(), cols.next().unwrap());
        let args: Vec<&str> = cols.collect();

        let work = tempfile::tempdir().unwrap();
        copy_dir(&tests.join("fixtures/run").join(fixture), work.path());
        let out = Command::new(env!("CARGO_BIN_EXE_mutsh"))
            .arg("run")
            .args(&args)
            .args(["--out", "result.json"])
            .current_dir(work.path())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{fixture} {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let got: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(work.path().join("result.json")).unwrap()).unwrap();
        let got: BTreeMap<String, String> = got["mutants"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| (m["id"].as_str().unwrap().into(), m["status"].as_str().unwrap().into()))
            .collect();
        let want: BTreeMap<String, String> = serde_json::from_str(
            &fs::read_to_string(tests.join(format!("golden/run/{fixture}.{label}.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(got, want, "{fixture} [{label}]");
        n += 1;
    }
    assert!(n >= 5, "ケースが少なすぎます: {n}");
}
