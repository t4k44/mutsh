//! `mutsh run` を、実際の bats で動かして確かめる(結果 JSON・終了コード・中断)。bats が要る(無ければ飛ばす)。

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

mod common;
use common::{copy_dir, missing, procs_with_arg, tests_dir};

fn mutsh_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn tiny() -> tempfile::TempDir {
    let work = tempfile::tempdir().unwrap();
    copy_dir(&tests_dir().join("fixtures/run/tiny"), work.path());
    work
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn results_json_goes_under_tests_by_default_and_has_the_expected_shape() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    let o = mutsh_in(work.path(), &["run", "tiny.sh", "tiny.bats"]);
    assert!(o.status.success(), "{}", err(&o));
    let path = work.path().join("tests/mutate-results.json"); // tests/ が無くても作る
    assert!(path.exists() && !work.path().join("mutate-results.json").exists());

    let r = json(&path);
    assert_eq!(
        (r["version"].as_u64(), r["target"].as_str(), r["tests"].as_str()),
        (Some(1), Some("tiny.sh"), Some("tiny.bats"))
    );
    let ms = r["mutants"].as_array().unwrap();
    let s = &r["summary"];
    let n = |k: &str| s[k].as_u64().unwrap() as usize;
    assert_eq!(n("total"), ms.len());
    assert_eq!((n("killed"), n("survived")), (6, 3));
    assert_eq!(
        n("killed") + n("survived") + n("unviable") + n("timeout") + n("equivalent") + n("skipped"),
        n("total")
    );
    assert_eq!(s["score"].as_f64(), Some(66.7)); // 6 / 9
    assert!(r["baseline_sec"].as_f64().unwrap() > 0.0 && r["duration_sec"].as_f64().unwrap() > 0.0);
    assert_eq!(r["timing"]["count"].as_u64(), Some(9));
    assert!(r["slow_tests"].as_array().unwrap().len() <= 10);

    // 行・列・op の順
    let keys: Vec<(u64, u64, String)> = ms
        .iter()
        .map(|m| {
            (
                m["line"].as_u64().unwrap(),
                m["col"].as_u64().unwrap(),
                m["op"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    for m in ms {
        for k in [
            "id",
            "line",
            "col",
            "op",
            "original",
            "mutated",
            "status",
            "duration_sec",
        ] {
            assert!(!m[k].is_null(), "{k}: {m}");
        }
    }

    // 画面には、件数と、生き残りの一覧
    let (stdout, stderr) = (out(&o), err(&o));
    assert!(
        stdout.contains("killed 6 / survived 3") && stdout.contains("score 66.7%"),
        "{stdout}"
    );
    assert_eq!(stdout.lines().filter(|l| l.starts_with("survived ")).count(), 3);
    assert!(
        stderr.contains("結果: ") && stderr.contains("mutate-results.json") && stderr.contains("baseline"),
        "{stderr}"
    );
    assert!(!stderr.contains("k="), "進捗の表示は、端末でなければ出さない: {stderr}");
}

#[test]
fn out_option_decides_where_the_results_go() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    let o = mutsh_in(
        work.path(),
        &[
            "run",
            "tiny.sh",
            "tiny.bats",
            "--first-only",
            "--out",
            "elsewhere/r.json",
        ],
    );
    assert!(o.status.success(), "{}", err(&o));
    assert!(work.path().join("elsewhere/r.json").exists() && !work.path().join("tests").exists());
}

#[test]
fn fail_under_sets_the_exit_code_from_the_score() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny(); // score 66.7
    assert_eq!(
        mutsh_in(work.path(), &["run", "tiny.sh", "tiny.bats", "--fail-under", "90"])
            .status
            .code(),
        Some(1)
    );
    assert_eq!(
        mutsh_in(work.path(), &["run", "tiny.sh", "tiny.bats", "--fail-under", "60"])
            .status
            .code(),
        Some(0)
    );
}

#[test]
fn skipped_mutants_are_recorded_with_their_reason_and_not_run() {
    if missing(&["bats"]) {
        return;
    }
    let work = tempfile::tempdir().unwrap();
    fs::write(
        work.path().join("x.sh"),
        "#!/usr/bin/env bash\n[[ -n \"$1\" ]] && echo hi   # mutate: skip 境界は見ない\n",
    )
    .unwrap();
    fs::write(
        work.path().join("x.bats"),
        "@test \"runs\" {\n  run bash x.sh a\n  [ \"$status\" -eq 0 ]\n}\n",
    )
    .unwrap();
    let o = mutsh_in(work.path(), &["run", "x.sh", "x.bats", "--out", "r.json"]);
    assert!(o.status.success(), "{}", err(&o));
    let r = json(&work.path().join("r.json"));
    let ms = r["mutants"].as_array().unwrap();
    assert!(
        !ms.is_empty()
            && ms
                .iter()
                .all(|m| m["status"] == "skipped" && m["note"] == "境界は見ない"),
        "{ms:?}"
    );
    assert_eq!(r["summary"]["skipped"].as_u64(), Some(ms.len() as u64));
    assert_eq!(r["summary"]["score"], Value::Null); // 対象が無い
    // 回していないので、時間は 0
    assert!(ms.iter().all(|m| m["duration_sec"].as_f64() == Some(0.0)));
    assert_eq!(
        mutsh_in(
            work.path(),
            &["run", "x.sh", "x.bats", "--out", "r.json", "--fail-under", "1"]
        )
        .status
        .code(),
        Some(1)
    ); // score が無いときも 1
}

#[test]
fn a_failing_baseline_exits_2_shows_the_output_and_writes_nothing() {
    if missing(&["bats"]) {
        return;
    }
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join("x.sh"), "echo a && echo b\n").unwrap();
    fs::write(work.path().join("x.bats"), "@test \"broken test\" {\n  false\n}\n").unwrap();
    let o = mutsh_in(work.path(), &["run", "x.sh", "x.bats"]);
    assert_eq!(o.status.code(), Some(2));
    let e = err(&o);
    assert!(
        e.contains("元のテストが通りません") && e.contains("bats") && e.contains("broken test"),
        "{e}"
    );
    assert!(!work.path().join("tests").exists(), "結果は書かない");
}

#[test]
fn a_baseline_that_does_not_finish_is_reported_as_a_timeout() {
    if missing(&["bats"]) {
        return;
    }
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join("x.sh"), "echo a && echo b\n").unwrap();
    fs::write(work.path().join("x.bats"), "@test \"slow\" {\n  sleep 30\n}\n").unwrap();
    let t0 = Instant::now();
    let o = mutsh_in(work.path(), &["run", "x.sh", "x.bats", "--timeout", "1"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("1 秒以内に終わりませんでした"), "{}", err(&o));
    assert!(t0.elapsed() < Duration::from_secs(15));
}

#[test]
fn options_for_the_next_stage_are_refused_loudly() {
    let work = tempfile::tempdir().unwrap();
    for args in [
        ["--rerun"].as_slice(),
        &["--lines", "1-3"],
        &["--ledger", "l.json"],
        &["--slowest", "3"],
    ] {
        let o = mutsh_in(work.path(), &[&["run", "x.sh", "x.bats"], args].concat());
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(
            err(&o).contains(args[0]) && err(&o).contains("E 段階"),
            "{args:?}: {}",
            err(&o)
        );
    }
}

#[test]
fn jq_ops_without_jq_on_the_path_is_an_error() {
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join("x.sh"), "echo a\n").unwrap();
    fs::write(work.path().join("x.bats"), "").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(["run", "x.sh", "x.bats", "--jq", "ops"])
        .env("PATH", "")
        .current_dir(work.path())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("--jq ops には jq が必要です"), "{}", err(&o));
}

#[test]
fn ctrl_c_stops_running_tests_writes_partial_results_and_exits_130() {
    if missing(&["bats"]) {
        return;
    }
    // 元のファイルのままなら速く、変異したら遅い(= ベースラインは速く、mutant は遅いテスト)
    let work = tempfile::tempdir().unwrap();
    fs::write(
        work.path().join("x.sh"),
        "#!/usr/bin/env bash\n[[ -n \"$1\" ]] && echo a && echo b\n",
    )
    .unwrap();
    fs::copy(work.path().join("x.sh"), work.path().join("orig.sh")).unwrap();
    fs::write(
        work.path().join("x.bats"),
        "@test \"slow when mutated\" {\n  if ! cmp -s x.sh orig.sh; then sleep 7.3149; fi\n  run bash x.sh a\n  [ \"$status\" -eq 0 ]\n}\n",
    )
    .unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(["run", "x.sh", "x.bats", "--jobs", "2", "--out", "r.json"])
        .current_dir(work.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let mut seen = String::new();
    loop {
        let mut line = String::new();
        assert!(
            stderr.read_line(&mut line).unwrap() > 0,
            "mutant の実行に入る前に終わりました: {seen}"
        );
        seen += &line;
        if line.contains("件を実行") {
            break;
        }
    }
    std::thread::sleep(Duration::from_millis(1500)); // テストが走り出すのを待つ
    assert!(!procs_with_arg("7.3149").is_empty(), "遅いテストが走っていません");
    let t0 = Instant::now();
    unsafe { libc::kill(child.id() as i32, libc::SIGINT) };

    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        assert!(t0.elapsed() < Duration::from_secs(10), "中断しても終わりません");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(status.code(), Some(130));
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut stderr, &mut rest).unwrap();
    assert!(rest.contains("中断しました"), "{rest}");
    assert!(work.path().join("r.json").exists(), "ここまでの結果は書く");
    std::thread::sleep(Duration::from_millis(200));
    let left = procs_with_arg("7.3149");
    assert!(left.is_empty(), "実行中のテストが残っています: {left:?}");
}
