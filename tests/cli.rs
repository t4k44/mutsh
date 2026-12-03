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

fn write(dir: &std::path::Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn list_picks_the_rules_by_extension_and_analyzes_the_target() {
    let dir = tempfile::tempdir().unwrap();
    let sh = write(dir.path(), "x.sh", "echo \"a\" # c\n");
    let fish = write(dir.path(), "x.fish", "echo a # c\n# d\n");

    let o = mutsh(&["list", &sh]);
    assert_eq!(o.status.code(), Some(70));
    assert!(
        err(&o).contains("bash のルール") && err(&o).contains("replace 9"),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).contains("comment 1 / 文字列 1 / jq プログラム 0"),
        "{}",
        err(&o)
    );

    let o = mutsh(&["list", &fish]);
    assert!(
        err(&o).contains("fish のルール") && err(&o).contains("replace 18"),
        "{}",
        err(&o)
    );
    assert!(err(&o).contains("comment 2 / 文字列 0"), "{}", err(&o)); // fish は comment だけ

    assert!(err(&mutsh(&["list", &fish, "--lang", "bash"])).contains("bash のルール"));
}

#[test]
fn list_on_a_real_fixture_counts_what_the_python_version_found() {
    let edge = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/analysis/edge.sh");
    let o = mutsh(&["list", edge]);
    assert!(
        err(&o).contains("comment 7 / 文字列 34 / jq プログラム 4"),
        "{}",
        err(&o)
    );
}

#[test]
fn missing_target_exits_2_and_names_it() {
    let o = mutsh(&["run", "/nonexistent/x.sh", "x.bats"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("x.sh"), "{}", err(&o));
}

#[test]
fn run_loads_rules_too_and_rules_option_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let sh = write(dir.path(), "x.sh", "echo a\n");
    let path = dir.path().join("my.json");
    let mut v: serde_json::Value = serde_json::from_str(include_str!("../rules/rules.json")).unwrap();
    v["replace"] = serde_json::json!([{"name": "only", "old": "a", "new": "b"}]);
    fs::write(&path, v.to_string()).unwrap();

    let o = mutsh(&["run", &sh, "x.bats", "--rules", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(70));
    assert!(err(&o).contains("replace 1"), "{}", err(&o));
}

#[test]
fn broken_rules_exit_2_and_name_the_problem() {
    let dir = tempfile::tempdir().unwrap();
    let sh = write(dir.path(), "x.sh", "echo a\n");
    let bad = write(dir.path(), "bad.json", "{}");
    let o = mutsh(&["list", &sh, "--rules", &bad]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("bad.json"), "{}", err(&o));

    let o = mutsh(&["list", &sh, "--rules", "/nonexistent/none.json"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("none.json"));
}

#[test]
fn invalid_option_values_are_usage_errors() {
    assert_eq!(mutsh(&["list", "x.sh", "--jq", "nope"]).status.code(), Some(2));
    assert_eq!(mutsh(&["ignore", "abc"]).status.code(), Some(2)); // --reason が必須
}
