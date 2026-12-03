//! 外から確かめる仕様テスト(A 段階)。バイナリを子プロセスで動かす。

use std::fs;
use std::process::{Command, Output};

fn mutsh(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mutsh")).args(args).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn version_comes_from_cargo_toml() {
    for flag in ["--version", "-V"] {
        let o = mutsh(&[flag]);
        assert!(o.status.success());
        assert_eq!(out(&o).trim(), format!("mutsh {}", env!("CARGO_PKG_VERSION")));
    }
}

#[test]
fn help_lists_the_subcommands() {
    let h = out(&mutsh(&["--help"]));
    for c in ["list", "run", "report", "ignore", "completion"] {
        assert!(h.contains(c), "{c} がない:\n{h}");
    }
}

#[test]
fn no_args_is_a_usage_error() {
    assert_eq!(mutsh(&[]).status.code(), Some(2));
}

#[test]
fn completion_for_fish_is_printed() {
    let o = mutsh(&["completion", "fish"]);
    assert!(o.status.success());
    let s = out(&o);
    assert!(s.contains("complete -c mutsh"), "{s}");
    assert!(s.contains("completion") && s.contains("quickfix"));
}

#[test]
fn run_help_shows_the_default_locations_under_tests() {
    let h = out(&mutsh(&["run", "--help"]));
    assert!(
        h.contains("tests/mutate-results.json") && h.contains("tests/.mutate-ignore.json"),
        "{h}"
    );
    assert!(h.contains("--no-abort") && h.contains("--no-pragma") && h.contains("--fail-under"));
}

#[test]
fn list_picks_the_rules_by_extension() {
    let sh = mutsh(&["list", "x.sh"]);
    assert_eq!(sh.status.code(), Some(70));
    assert!(
        err(&sh).contains("bash のルール") && err(&sh).contains("replace 9"),
        "{}",
        err(&sh)
    );

    let fish = mutsh(&["list", "x.fish"]);
    assert!(
        err(&fish).contains("fish のルール") && err(&fish).contains("replace 18"),
        "{}",
        err(&fish)
    );

    let forced = mutsh(&["list", "x.fish", "--lang", "bash"]);
    assert!(err(&forced).contains("bash のルール"));
}

#[test]
fn run_loads_rules_too_and_rules_option_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("my.json");
    let mut v: serde_json::Value = serde_json::from_str(include_str!("../rules/rules.json")).unwrap();
    v["replace"] = serde_json::json!([{"name": "only", "old": "a", "new": "b"}]);
    fs::write(&path, v.to_string()).unwrap();

    let o = mutsh(&["run", "x.sh", "x.bats", "--rules", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(70));
    assert!(err(&o).contains("replace 1"), "{}", err(&o));
}

#[test]
fn broken_rules_exit_2_and_name_the_problem() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.json");
    fs::write(&bad, "{}").unwrap();
    let o = mutsh(&["list", "x.sh", "--rules", bad.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("bad.json"), "{}", err(&o));

    let o = mutsh(&["list", "x.sh", "--rules", "/nonexistent/none.json"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("none.json"));
}

#[test]
fn invalid_option_values_are_usage_errors() {
    assert_eq!(mutsh(&["list", "x.sh", "--jq", "nope"]).status.code(), Some(2));
    assert_eq!(mutsh(&["ignore", "abc"]).status.code(), Some(2)); // --reason が必須
}
