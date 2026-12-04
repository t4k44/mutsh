//! `mutsh list` の表示が、Python 版の `mutate list` と同じかを確かめる。
//!
//! 組み合わせは `tests/golden/list/cases.txt`、正解は `tests/golden/list/<入力>.<ラベル>.txt`
//! (`tools/regen_golden.fish` が Python 版から作る)。入力のあるディレクトリで動かすので、ID に入る名前はファイル名。

use std::fs;
use std::process::Command;

mod common;
use common::tests_dir;

#[test]
fn list_output_matches_the_python_version() {
    let tests = tests_dir();
    let cases = fs::read_to_string(tests.join("golden/list/cases.txt")).unwrap();
    let mut n = 0;
    for line in cases
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
    {
        let mut cols = line.split_whitespace();
        let (fixture, label) = (cols.next().unwrap(), cols.next().unwrap());
        let args: Vec<&str> = cols.collect();

        let out = Command::new(env!("CARGO_BIN_EXE_mutsh"))
            .arg("list")
            .arg(fixture)
            .args(&args)
            .current_dir(tests.join("fixtures/corpus"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{fixture} {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let want = fs::read_to_string(tests.join(format!("golden/list/{fixture}.{label}.txt"))).unwrap();
        assert_eq!(String::from_utf8(out.stdout).unwrap(), want, "{fixture} [{label}]");
        n += 1;
    }
    assert!(n >= 5, "ケースが少なすぎます: {n}");
}
