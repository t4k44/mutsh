//! 外から確かめる仕様テスト。バイナリを子プロセスで動かす。

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use mutsh::mutants::mutant_id;

fn mutsh_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn mutsh(args: &[&str]) -> Output {
    mutsh_in(Path::new("."), args)
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

// ---- A: CLI の骨組み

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
fn invalid_option_values_are_usage_errors() {
    assert_eq!(mutsh(&["list", "x.sh", "--jq", "nope"]).status.code(), Some(2));
    assert_eq!(mutsh(&["ignore", "abc"]).status.code(), Some(2)); // --reason が必須
}

// ---- B・C: list

#[test]
fn list_prints_mutants_in_the_python_format() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "x.sh", "a && b\n");
    let o = mutsh_in(dir.path(), &["list", "x.sh"]);
    assert!(o.status.success(), "{}", err(&o));
    let id = mutant_id("x.sh", "and_to_or", "a && b", 0, 0);
    let op = format!("{:<22}", "and_to_or"); // op は 22 桁に左寄せ(Python 版と同じ)
    assert_eq!(out(&o), format!("   1  {id}  {op} a && b  =>  a || b\n1 mutants\n"));
    // 実際の空白の数も固定しておく(and_to_or の 9 文字 + 13 桁の余白 + 区切り 1 つ = 14)
    assert!(out(&o).contains(&format!("and_to_or{}a && b", " ".repeat(14))));
}

#[test]
fn list_marks_skipped_mutants_and_counts_them() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "x.sh", "a && b  # mutate: skip 理由\nc && d\n");
    let s = out(&mutsh_in(dir.path(), &["list", "x.sh"]));
    let lines: Vec<&str> = s.lines().collect();
    assert!(
        lines[0].ends_with("a || b  [skip]") && !lines[1].contains("[skip]"),
        "{s}"
    );
    assert_eq!(lines[2], "2 mutants (うち skip 1)");

    // --no-pragma なら pragma は効かない(コメントも行の一部)
    let s = out(&mutsh_in(dir.path(), &["list", "x.sh", "--no-pragma"]));
    assert!(!s.contains("[skip]") && s.ends_with("2 mutants\n"), "{s}");
}

#[test]
fn list_options_change_what_is_generated() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "x.sh", "a && b && c\nu=\"https://x\"\njq -r '.a + 1' f\n");
    let count = |extra: &[&str]| {
        let mut args = vec!["list", "x.sh"];
        args.extend(extra);
        out(&mutsh_in(dir.path(), &args)).lines().last().unwrap().to_string()
    };
    assert_eq!(count(&[]), "2 mutants");
    assert_eq!(count(&["--first-only"]), "1 mutants");
    assert_eq!(count(&["--strings", "data"]), "3 mutants");
    assert_eq!(count(&["--jq", "ops"]), "5 mutants"); // bash の 2 つ + jq の ` + `、数 1 の +1 / -1
    let s = out(&mutsh_in(dir.path(), &["list", "x.sh", "--jq", "ops"]));
    assert!(
        s.contains("jq_add_to_sub") && s.contains("jq_int_plus1") && s.contains("jq_int_minus1"),
        "{s}"
    );
}

#[test]
fn list_uses_the_path_relative_to_root_for_ids() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "proj/sub/x.sh", "a && b\n");
    // cwd は root の外。target は cwd 基準、root は --root
    let o = mutsh_in(dir.path(), &["list", "proj/sub/x.sh", "--root", "proj"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(
        out(&o).contains(&mutant_id("sub/x.sh", "and_to_or", "a && b", 0, 0)),
        "{}",
        out(&o)
    );

    // root の外にある対象はエラー
    let o = mutsh_in(dir.path(), &["list", "proj/sub/x.sh", "--root", "proj/sub/.."]);
    assert!(o.status.success()); // `..` を含んでいても、解決すれば root の中
    write(dir.path(), "other/y.sh", "a && b\n");
    let o = mutsh_in(dir.path(), &["list", "other/y.sh", "--root", "proj"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("y.sh") && err(&o).contains("外"), "{}", err(&o));
}

#[test]
fn list_picks_the_language_by_extension_and_lang_overrides_it() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "x.fish", "test -n \"$a\"; and test -z \"$b\"\n");
    let fish = out(&mutsh_in(dir.path(), &["list", "x.fish"]));
    assert!(fish.contains("and_cmd_to_or"), "{fish}"); // fish のルール
    let bash = out(&mutsh_in(dir.path(), &["list", "x.fish", "--lang", "bash"]));
    assert!(
        !bash.contains("and_cmd_to_or") && bash.contains("test_n_to_z"),
        "{bash}"
    ); // bash のルール
}

#[test]
fn list_picks_the_language_by_the_shebang_when_the_extension_does_not_decide() {
    let dir = tempfile::tempdir().unwrap();
    let body = "test -n \"$a\"; and test -z \"$b\"\n";
    write(dir.path(), "tool", &format!("#!/usr/bin/env fish\n{body}"));
    let o = mutsh_in(dir.path(), &["list", "tool"]);
    assert!(
        out(&o).contains("and_cmd_to_or"),
        "拡張子なしは、シバンで fish: {}",
        out(&o)
    ); // fish のルール
    assert_eq!(err(&o), "", "警告は出ない");

    // 拡張子が決まるなら、シバンより拡張子
    write(dir.path(), "tool.sh", &format!("#!/usr/bin/env fish\n{body}"));
    let o = mutsh_in(dir.path(), &["list", "tool.sh"]);
    assert!(
        !out(&o).contains("and_cmd_to_or") && out(&o).contains("test_n_to_z"),
        "{}",
        out(&o)
    );

    // --lang の指定が最優先
    let o = mutsh_in(dir.path(), &["list", "tool", "--lang", "bash"]);
    assert!(
        !out(&o).contains("and_cmd_to_or") && out(&o).contains("test_n_to_z"),
        "{}",
        out(&o)
    );

    // bash のシバンは bash
    write(dir.path(), "tool2", &format!("#!/bin/bash\n{body}"));
    let o = mutsh_in(dir.path(), &["list", "tool2"]);
    assert!(out(&o).contains("test_n_to_z") && err(&o).is_empty(), "{}", out(&o));
}

#[test]
fn list_warns_about_an_unsupported_interpreter_and_falls_back_to_bash() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "tool", "#!/usr/bin/env zsh\ntest -n \"$a\"\n");
    let o = mutsh_in(dir.path(), &["list", "tool"]);
    assert!(o.status.success(), "警告だけで、止めない: {}", err(&o));
    let e = err(&o);
    assert!(e.contains("警告") && e.contains("zsh") && e.contains("--lang"), "{e}");
    assert!(out(&o).contains("test_n_to_z"), "bash のルールで作る: {}", out(&o));
    // 警告は stderr だけ。list の表示(stdout)は変わらない
    assert!(!out(&o).contains("警告"), "{}", out(&o));
}

#[test]
fn list_rules_option_replaces_the_default_rules() {
    let dir = tempfile::tempdir().unwrap();
    let sh = write(dir.path(), "x.sh", "a && b\n");
    let mut v: serde_json::Value = serde_json::from_str(include_str!("../rules/rules.json")).unwrap();
    v["replace"] = serde_json::json!([{"name": "only", "old": "&&", "new": "||"}]);
    let rules = write(dir.path(), "my.json", &v.to_string());
    let s = out(&mutsh(&[
        "list",
        &sh,
        "--root",
        dir.path().to_str().unwrap(),
        "--rules",
        &rules,
    ]));
    assert!(
        s.contains("only") && !s.contains("and_to_or") && s.ends_with("1 mutants\n"),
        "{s}"
    );
}

#[test]
fn list_with_unbalanced_pragma_exits_2_and_names_file_and_line() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/corpus");
    let o = mutsh_in(&fixtures, &["list", "pragma_err1.sh"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        err(&o).contains("pragma_err1.sh: 5 行目: skip-start が入れ子です"),
        "{}",
        err(&o)
    );
    assert!(out(&o).is_empty());
    // --no-pragma なら読まないので通る
    assert!(
        mutsh_in(&fixtures, &["list", "pragma_err1.sh", "--no-pragma"])
            .status
            .success()
    );
}

#[test]
fn list_survives_a_reader_that_closes_early() {
    // `mutsh list | head -1` のように、読み手が先に閉じても、panic せず静かに終わる
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "big.sh", &"a && b\n".repeat(20_000));
    let mut child = Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(["list", "big.sh"])
        .current_dir(dir.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap(); // 1 行読んで、読み手を閉じる
    assert!(first.contains("and_to_or"), "{first}");
    let o = child.wait_with_output().unwrap();
    assert!(!err(&o).contains("panicked") && err(&o).is_empty(), "{}", err(&o));
}

#[test]
fn missing_and_unreadable_targets_exit_2_and_name_the_file() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "x.bats", "");
    let o = mutsh_in(dir.path(), &["run", "/nonexistent/x.sh", "x.bats"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("x.sh"), "{}", err(&o));

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("bin.sh"), [0xff, 0xfe, b'\n']).unwrap(); // UTF-8 ではない
    let o = mutsh_in(dir.path(), &["list", "bin.sh"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("bin.sh"), "{}", err(&o));
}

#[test]
fn broken_rules_exit_2_and_name_the_problem() {
    let dir = tempfile::tempdir().unwrap();
    let sh = write(dir.path(), "x.sh", "echo a\n");
    let bad = write(dir.path(), "bad.json", "{}");
    let o = mutsh(&["list", &sh, "--root", dir.path().to_str().unwrap(), "--rules", &bad]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("bad.json"), "{}", err(&o));

    let o = mutsh(&[
        "list",
        &sh,
        "--root",
        dir.path().to_str().unwrap(),
        "--rules",
        "/nonexistent/none.json",
    ]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("none.json"));
}

#[cfg(target_os = "linux")]
#[test]
fn list_exits_2_when_stdout_cannot_be_written() {
    // BrokenPipe 以外の書き込み失敗(/dev/full の ENOSPC)は、握りつぶさずに終了コード 2
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "x.sh", "a && b\n");
    let full = fs::OpenOptions::new().write(true).open("/dev/full").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_mutsh"))
        .args(["list", "x.sh"])
        .current_dir(dir.path())
        .stdout(full)
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).starts_with("error: "), "{}", err(&o));
}
