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

    // 画面には、report と同じ表示(件数・score・生き残りの一覧)
    let (stdout, stderr) = (out(&o), err(&o));
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines[0],
        "mutants: 9  killed: 6  survived: 3  unviable: 0  timeout: 0  equivalent: 0  skipped: 0"
    );
    assert!(lines[1].starts_with("score: 66.7%   ("), "{stdout}");
    assert!(stdout.contains("\nsurvived (tiny.sh):\n"), "{stdout}");
    assert_eq!(stdout.lines().filter(|l| l.starts_with("       - ")).count(), 3); // 生き残りの diff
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
fn a_target_that_fails_the_syntax_check_stops_before_the_baseline() {
    if missing(&["bats"]) {
        return;
    }
    // fish の構文を、bash として読ませる(拡張子 .sh なので bash になる)。全 mutant が unviable になる状況
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join("x.sh"), "function f\n    echo a\nend\n").unwrap();
    fs::write(
        work.path().join("x.bats"),
        "@test \"never run\" {\n  touch ran.marker\n}\n",
    )
    .unwrap();
    let o = mutsh_in(work.path(), &["run", "x.sh", "x.bats"]);
    assert_eq!(o.status.code(), Some(2));
    let e = err(&o);
    assert!(
        e.contains("構文チェックを通りません") && e.contains("bash -n x.sh") && e.contains("--lang"),
        "{e}"
    );
    assert!(e.contains("拡張子"), "判定の根拠(拡張子)を示す: {e}");
    assert!(!e.contains("ベースライン"), "時間のかかるベースラインの前に止める: {e}");
    assert!(!work.path().join("ran.marker").exists(), "テストは回さない");
    assert!(!work.path().join("tests").exists(), "結果は書かない");
}

#[test]
fn lang_option_fixes_a_wrong_guess_and_the_run_proceeds() {
    if missing(&["bats", "fish"]) {
        return;
    }
    // 拡張子 .sh の中身が fish: 既定では bash の構文チェックで止まるが、--lang fish なら進む
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join("x.sh"), "function f\n    echo a\nend\n").unwrap();
    fs::write(work.path().join("x.bats"), "@test \"ok\" {\n  true\n}\n").unwrap();
    let o = mutsh_in(work.path(), &["run", "x.sh", "x.bats", "--lang", "fish"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains("lang=fish"), "{}", err(&o));
}

#[test]
fn an_extensionless_fish_target_is_run_as_fish_by_its_shebang() {
    if missing(&["fish"]) {
        return;
    }
    // tiny_fish の対象を、拡張子なしの実行ファイルにして、シバンを付ける
    let work = tempfile::tempdir().unwrap();
    copy_dir(&tests_dir().join("fixtures/run/tiny_fish"), work.path());
    let body = fs::read_to_string(work.path().join("tiny.fish")).unwrap();
    fs::remove_file(work.path().join("tiny.fish")).unwrap();
    fs::write(work.path().join("tiny"), format!("#!/usr/bin/env fish\n{body}")).unwrap();
    let t = work.path().join("tests/test_tiny.fish");
    let text = fs::read_to_string(&t).unwrap().replace("../tiny.fish", "../tiny");
    fs::write(&t, text).unwrap();

    let o = mutsh_in(work.path(), &["run", "tiny", "tests"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains("lang=fish"), "シバンから fish と判定する: {}", err(&o));
    let r = json(&work.path().join("tests/mutate-results.json"));
    let n = |k: &str| r["summary"][k].as_u64().unwrap();
    assert_eq!(n("unviable"), 0, "bash と取り違えると、全部 unviable になる");
    assert!(n("killed") > 0, "{r}");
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

// ---- 台帳・再開・行範囲・report

fn run_tiny(work: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["run", "tiny.sh", "tiny.bats"];
    args.extend(extra);
    let o = mutsh_in(work, &args);
    assert!(o.status.success(), "{}", err(&o));
    o
}

fn results_of(work: &Path) -> Value {
    json(&work.join("tests/mutate-results.json"))
}

fn status_of(r: &Value, id: &str) -> String {
    r["mutants"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap()["status"]
        .as_str()
        .unwrap()
        .to_string()
}

fn survivors(r: &Value) -> Vec<String> {
    r["mutants"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["status"] == "survived")
        .map(|m| m["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn ignore_records_an_equivalent_mutant_and_the_next_run_excludes_it_from_the_score() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    run_tiny(work.path(), &[]);
    let id = survivors(&results_of(work.path()))[0].clone();

    let o = mutsh_in(work.path(), &["ignore", &id, "--reason", "等価: 境界は見ない"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(
        out(&o).contains("tests/.mutate-ignore.json に追加しました: "),
        "{}",
        out(&o)
    ); // tests/ が無くても作る
    let ledger = json(&work.path().join("tests/.mutate-ignore.json"));
    assert_eq!(
        (
            ledger["version"].as_u64(),
            ledger["equivalent"][0]["id"].as_str(),
            ledger["equivalent"][0]["reason"].as_str()
        ),
        (Some(1), Some(id.as_str()), Some("等価: 境界は見ない"))
    );
    assert_eq!(ledger["equivalent"][0]["target"], "tiny.sh");

    run_tiny(work.path(), &[]);
    let r = results_of(work.path());
    assert_eq!(status_of(&r, &id), "equivalent");
    let m = r["mutants"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == id.as_str())
        .unwrap();
    assert_eq!(
        (m["note"].as_str(), m["duration_sec"].as_f64()),
        (Some("等価: 境界は見ない"), Some(0.0))
    ); // 回さない
    let s = &r["summary"];
    assert_eq!(
        (s["equivalent"].as_u64(), s["survived"].as_u64(), s["score"].as_f64()),
        (Some(1), Some(2), Some(75.0))
    ); // 6 / (6 + 2)
    assert_eq!(r["timing"]["count"].as_u64(), Some(8));
}

#[test]
fn ledger_option_and_root_decide_where_the_ledger_lives() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    run_tiny(work.path(), &["--out", "r.json"]);
    let id = survivors(&json(&work.path().join("r.json")))[0].clone();
    let o = mutsh_in(
        work.path(),
        &[
            "ignore",
            &id,
            "--reason",
            "x",
            "--results",
            "r.json",
            "--ledger",
            "elsewhere/l.json",
        ],
    );
    assert!(o.status.success(), "{}", err(&o));
    assert!(work.path().join("elsewhere/l.json").exists() && !work.path().join("tests").exists());
    // run は、同じ --ledger を読む
    let o = mutsh_in(
        work.path(),
        &[
            "run",
            "tiny.sh",
            "tiny.bats",
            "--out",
            "r2.json",
            "--ledger",
            "elsewhere/l.json",
        ],
    );
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(status_of(&json(&work.path().join("r2.json")), &id), "equivalent");
}

#[test]
fn ignore_with_an_unknown_id_or_without_results_exits_2() {
    let work = tempfile::tempdir().unwrap();
    let o = mutsh_in(work.path(), &["ignore", "abc123", "--reason", "x"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        err(&o).contains("abc123") && err(&o).contains("mutate-results.json"),
        "{}",
        err(&o)
    );
    assert!(!work.path().join("tests").exists(), "何も作らない");

    fs::create_dir_all(work.path().join("tests")).unwrap();
    fs::write(work.path().join("tests/mutate-results.json"), r#"{"version":1,"target":"x","tests":"t","summary":{"total":0,"killed":0,"survived":0,"unviable":0,"timeout":0,"equivalent":0,"skipped":0,"score":null},"duration_sec":0.0,"baseline_sec":0.0,"timing":{"count":0,"total_sec":0.0,"avg_sec":0.0,"median_sec":0.0,"max_sec":0.0},"slow_tests":[],"mutants":[]}"#).unwrap();
    let o = mutsh_in(work.path(), &["ignore", "abc123", "--reason", "x"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("abc123"), "{}", err(&o));
}

#[test]
fn rerun_carries_killed_results_and_reruns_only_the_survivors() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    run_tiny(work.path(), &[]);
    let before = results_of(work.path());

    let o = run_tiny(work.path(), &["--rerun"]);
    assert!(
        err(&o).contains("mutants 3 件を実行") && err(&o).contains("引き継ぎ 6 件"),
        "{}",
        err(&o)
    );
    let after = results_of(work.path());
    let get = |r: &Value, id: &str| {
        r["mutants"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()
            .clone()
    };
    for m in before["mutants"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["status"] == "killed")
    {
        assert_eq!(
            get(&after, m["id"].as_str().unwrap()),
            *m,
            "killed は、前回の結果をそのまま引き継ぐ"
        );
    }
    assert_eq!(survivors(&before), survivors(&after));
    assert_eq!(after["summary"]["total"], before["summary"]["total"]);
}

#[test]
fn rerun_without_a_previous_result_runs_everything() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    let o = run_tiny(work.path(), &["--rerun"]);
    assert!(
        err(&o).contains("mutants 9 件を実行") && err(&o).contains("引き継ぎ 0 件"),
        "{}",
        err(&o)
    );
}

#[test]
fn lines_runs_only_the_range_and_keeps_the_other_results() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny(); // 4 行目: test_z_to_n、5 行目: delete_statement、8 行目以降はそれ以外
    run_tiny(work.path(), &[]);
    let before = results_of(work.path());

    let o = run_tiny(work.path(), &["--lines", "4-5"]);
    assert!(
        err(&o).contains("mutants 2 件を実行") && err(&o).contains("引き継ぎ 7 件"),
        "{}",
        err(&o)
    );
    let after = results_of(work.path());
    assert_eq!(after["summary"]["total"], before["summary"]["total"]); // 範囲の外も、前回のものが残る

    // 前回の結果が無ければ、範囲の外は載せない
    let fresh = tiny();
    let o = run_tiny(fresh.path(), &["--lines", "4-5"]);
    assert!(
        err(&o).contains("mutants 2 件を実行") && err(&o).contains("引き継ぎ 0 件"),
        "{}",
        err(&o)
    );
    assert_eq!(results_of(fresh.path())["summary"]["total"].as_u64(), Some(2));
}

#[test]
fn a_bad_lines_range_is_a_usage_error() {
    for (bad, hint) in [("5-3", "逆"), ("abc", "整数"), ("0", "1 以上")] {
        let o = mutsh_in(Path::new("."), &["run", "x.sh", "x.bats", "--lines", bad]);
        assert_eq!(o.status.code(), Some(2), "{bad}");
        assert!(err(&o).contains(hint), "{bad}: {}", err(&o));
    }
}

#[test]
fn report_prints_what_run_printed_and_supports_quickfix_and_slowest() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    let ran = run_tiny(work.path(), &[]);
    let rep = mutsh_in(work.path(), &["report"]);
    assert!(rep.status.success(), "{}", err(&rep));
    assert_eq!(out(&rep), out(&ran), "run の最後の表示は、report と同じ");

    let qf = out(&mutsh_in(work.path(), &["report", "--quickfix"]));
    assert_eq!(qf.lines().count(), 3);
    assert!(
        qf.lines()
            .all(|l| l.starts_with("tiny.sh:") && l.contains(": survived [") && l.ends_with(')')),
        "{qf}"
    );

    let slow = out(&mutsh_in(work.path(), &["report", "--slowest", "3"]));
    assert!(
        slow.contains("遅い mutant(上位 3):") && slow.contains("遅いテスト(ベースライン、上位 3):"),
        "{slow}"
    );
    // run --slowest も同じ表示
    let o = run_tiny(work.path(), &["--rerun", "--slowest", "2"]);
    assert!(out(&o).contains("遅い mutant(上位 2):"), "{}", out(&o));

    // --root と、ファイルの直接指定(rerun で結果が書き換わったので、そのあとの report と比べる)
    let latest = out(&mutsh_in(work.path(), &["report"]));
    let parent = work.path().parent().unwrap();
    let name = work.path().file_name().unwrap().to_str().unwrap();
    assert_eq!(out(&mutsh_in(parent, &["report", "--root", name])), latest);
    assert_eq!(
        out(&mutsh_in(
            parent,
            &["report", &format!("{name}/tests/mutate-results.json")]
        )),
        latest
    );
}

#[test]
fn report_without_results_exits_2() {
    let work = tempfile::tempdir().unwrap();
    let o = mutsh_in(work.path(), &["report"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        err(&o).contains("mutate-results.json") && err(&o).contains("がありません"),
        "{}",
        err(&o)
    );
    // 読めない(版が違う)結果は、読めないと言う
    fs::write(work.path().join("r.json"), r#"{"version": 9}"#).unwrap();
    let o = mutsh_in(work.path(), &["report", "r.json"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("r.json"), "{}", err(&o));
}
// ---- F1: Python 版の test_cli.py から移した 2 件(`tests/run_e2e.rs` の末尾に足す)

/// bats が `--timing` に対応しているか(古い bats には無い)。
fn bats_has_timing() -> bool {
    Command::new("bats")
        .arg("--help")
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout).contains("--timing")
                || String::from_utf8_lossy(&o.stderr).contains("--timing")
        })
        .unwrap_or(false)
}

#[test]
fn slow_tests_come_from_the_baseline_timing_slowest_first() {
    if missing(&["bats"]) {
        return;
    }
    if !bats_has_timing() {
        eprintln!("skip: bats が --timing に対応していません");
        return;
    }
    let work = tiny();
    run_tiny(work.path(), &[]);
    let r = results_of(work.path());

    // ベースラインの `bats --timing` から、テストごとの時間が結果に残る(遅い順、tiny.bats の 3 件)
    let slow = r["slow_tests"].as_array().unwrap();
    let ms: Vec<u64> = slow.iter().map(|t| t["ms"].as_u64().unwrap()).collect();
    let mut desc = ms.clone();
    desc.sort_by(|a, b| b.cmp(a));
    assert_eq!(ms, desc, "遅い順になっていません: {slow:?}");
    let mut names: Vec<&str> = slow.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort();
    let mut want = [
        "名前を渡すと挨拶する",
        "名前なしは使い方を出して終了コード2",
        "第2引数があれば extra を出す",
    ];
    want.sort();
    assert_eq!(names, want, "{slow:?}");

    // mutant 1 件あたりの時間(テストを回した 9 件)
    let t = &r["timing"];
    let f = |k: &str| t[k].as_f64().unwrap();
    assert_eq!(t["count"].as_u64(), Some(9));
    assert!(
        f("avg_sec") > 0.0 && f("median_sec") > 0.0 && f("median_sec") <= f("max_sec"),
        "{t}"
    );
}

#[test]
fn rerun_picks_up_tests_added_after_the_previous_run() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    run_tiny(work.path(), &[]);
    let before = survivors(&results_of(work.path()));
    assert_eq!(before.len(), 3, "前提: 最初は 3 件が生き残る");

    // count を確かめるテストを足す。これで、生き残っていた mutant を検出できるようになる
    let bats = work.path().join("tiny.bats");
    let mut text = fs::read_to_string(&bats).unwrap();
    text.push_str(
        r#"
@test "count を出す" {
  run bash "$BATS_TEST_DIRNAME/tiny.sh" w
  [ "${lines[1]}" = "count=2" ]
}
"#,
    );
    fs::write(&bats, text).unwrap();

    let o = run_tiny(work.path(), &["--rerun"]);
    assert!(
        err(&o).contains("mutants 3 件を実行") && err(&o).contains("引き継ぎ 6 件"),
        "{}",
        err(&o)
    ); // 回すのは前回の survived の 3 件だけ
    let after = survivors(&results_of(work.path()));
    assert!(
        after.is_empty(),
        "新しいテストで検出できるはず。まだ生き残り: {after:?}"
    );
}

fn bats_has_abort() -> bool {
    Command::new("bats")
        .arg("--help")
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout).contains("--abort")
                || String::from_utf8_lossy(&o.stderr).contains("--abort")
        })
        .unwrap_or(false)
}

fn timeout_secs(stderr: &str) -> f64 {
    let rest = stderr.split("timeout=").nth(1).expect("timeout= がありません");
    rest.split('s').next().unwrap().parse().unwrap()
}

#[test]
fn run_header_shows_the_effective_abort_and_timeout() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    // 明示した --timeout は、そのまま使う(`>` を `<` にすると 30 秒になる)
    let o = run_tiny(work.path(), &["--first-only", "--timeout", "45"]);
    assert!(err(&o).contains("timeout=45s"), "{}", err(&o));
    assert!(err(&o).contains(&format!("abort={}", bats_has_abort())), "{}", err(&o));
    // 既定は、ベースラインが速ければ下限の 30 秒
    let o = run_tiny(work.path(), &["--first-only"]);
    assert!(err(&o).contains("timeout=30s"), "{}", err(&o));
    // --no-abort なら abort は使わない
    let o = run_tiny(work.path(), &["--first-only", "--no-abort"]);
    assert!(err(&o).contains("abort=false"), "{}", err(&o));
}

#[test]
fn default_timeout_is_ten_times_a_slow_baseline() {
    if missing(&["bats"]) {
        return;
    }
    // 全 mutant を skip にして、ベースラインだけを回す(遅いテストを mutant の数だけ繰り返さない)
    let work = tempfile::tempdir().unwrap();
    fs::write(
        work.path().join("x.sh"),
        "#!/usr/bin/env bash\n[[ -n \"$1\" ]] && echo hi   # mutate: skip\n",
    )
    .unwrap();
    fs::write(work.path().join("x.bats"), "@test \"slow\" {\n  sleep 3.5\n}\n").unwrap();
    let o = mutsh_in(work.path(), &["run", "x.sh", "x.bats", "--out", "r.json"]);
    assert!(o.status.success(), "{}", err(&o));
    // base * 10 は 35 秒以上。`+ 10` や `/ 10` にすると、下限の 30 秒になる
    let t = timeout_secs(&err(&o));
    assert!(t >= 35.0, "timeout={t}\n{}", err(&o));
}

#[test]
fn fail_under_passes_when_the_score_equals_the_minimum() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny(); // score 66.7
    run_tiny(work.path(), &[]);
    let code = |min: &str| {
        mutsh_in(
            work.path(),
            &["run", "tiny.sh", "tiny.bats", "--rerun", "--fail-under", min],
        )
        .status
        .code()
    };
    assert_eq!(code("66.7"), Some(0)); // ちょうどなら通る(`<` を `<=` にすると 1)
    assert_eq!(code("66.8"), Some(1));
}

/// 疑似端末を作る。(master, slave)
fn pty() -> (fs::File, fs::File) {
    use std::os::fd::FromRawFd;
    let (mut m, mut s) = (0, 0);
    let r = unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null(), std::ptr::null()) };
    assert_eq!(r, 0, "openpty に失敗しました");
    unsafe { (fs::File::from_raw_fd(m), fs::File::from_raw_fd(s)) }
}

/// slave を持つ全員が閉じる(EIO)まで読む。
fn read_all(mut master: fs::File) -> String {
    let mut buf = Vec::new();
    let _ = std::io::Read::read_to_end(&mut master, &mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

#[test]
fn progress_counts_are_shown_on_a_terminal() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    let (master, slave) = pty();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(["run", "tiny.sh", "tiny.bats"])
        .env("TERM", "xterm")
        .current_dir(work.path())
        .stdout(Stdio::null())
        .stderr(slave) // 端末のときだけ、進捗(k= s= u= t=)が出る
        .spawn()
        .unwrap();
    let screen = read_all(master);
    assert!(child.wait().unwrap().success());
    assert!(screen.contains("k=6 s=3 u=0 t=0"), "{screen:?}");
}

#[test]
fn unviable_mutants_are_counted_on_a_terminal() {
    if missing(&["bats"]) {
        return;
    }
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join("x.sh"), "#!/usr/bin/env bash\necho a && echo b\n").unwrap();
    fs::write(
        work.path().join("x.bats"),
        "@test \"runs\" {\n  run bash x.sh\n  [ \"$status\" -eq 0 ]\n}\n",
    )
    .unwrap();
    // 構文エラーになる変更だけを作るルール(`&&` → `&&&`)
    let mut v: Value = serde_json::from_str(include_str!("../rules/rules.json")).unwrap();
    v["replace"] = serde_json::json!([{"name": "broken", "old": "&&", "new": "&&&"}]);
    fs::write(work.path().join("my.json"), v.to_string()).unwrap();

    let (master, slave) = pty();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(["run", "x.sh", "x.bats", "--rules", "my.json", "--out", "r.json"])
        .env("TERM", "xterm")
        .current_dir(work.path())
        .stdout(Stdio::null())
        .stderr(slave)
        .spawn()
        .unwrap();
    let screen = read_all(master);
    assert!(child.wait().unwrap().success());
    assert!(screen.contains("k=0 s=0 u=1 t=0"), "{screen:?}");
}

#[test]
fn report_uses_color_only_on_a_terminal_without_no_color() {
    if missing(&["bats"]) {
        return;
    }
    let work = tiny();
    run_tiny(work.path(), &[]);
    let has_escape = |no_color: bool| {
        let (master, slave) = pty();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mutsh"));
        cmd.arg("report")
            .current_dir(work.path())
            .stdout(slave)
            .env_remove("NO_COLOR");
        if no_color {
            cmd.env("NO_COLOR", "1");
        }
        let mut child = cmd.spawn().unwrap();
        drop(cmd); // 親が持っている slave を閉じる
        let screen = read_all(master);
        child.wait().unwrap();
        screen.contains('\x1b')
    };
    assert!(has_escape(false), "端末なら色が付く");
    assert!(!has_escape(true), "NO_COLOR があれば付かない");
}
