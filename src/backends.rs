//! テストランナー(bats / ftest)ごとの違い: 起動コマンドと、mutant が生き残ったかの判定。

use std::path::Path;
use std::sync::{LazyLock, OnceLock};

use clap::ValueEnum;
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RunnerChoice {
    /// テストのパスで決める(.bats なら bats、それ以外は ftest)
    Auto,
    Bats,
    Ftest,
}

/// ベースライン(変更なしのテスト)が通ったときに記録する、生き残りの判定の基準。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// 終了コード 0 なら生き残り(bats)
    ExitZero,
    /// 終了コード 0 かつ集計が `Passed: <この件数>, Failed: 0` なら生き残り(ftest)
    Passed(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runner {
    Bats,
    /// fish 用の ftest。`exe` はその起動コマンド。
    ///
    /// 途中で `exit 0` するなどでテストが最後まで走らなかった mutant は、集計行がない・件数が違うので killed になる。
    Ftest {
        exe: Vec<String>,
    },
}

/// `bats --timing` の、遅いテスト。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlowTest {
    pub name: String,
    pub ms: u64,
}

static SUMMARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^Passed: (\d+), Failed: (\d+)$").unwrap());
static TIMING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:not )?ok \d+ (.*) in (\d+)ms\b").unwrap());

/// ftest の最後の集計行 `Passed: N, Failed: M` を (N, M) で返す。なければ None。
pub fn ftest_summary(out: &str) -> Option<(usize, usize)> {
    let c = SUMMARY.captures_iter(out).last()?;
    Some((c[1].parse().ok()?, c[2].parse().ok()?))
}

/// `bats --timing` の TAP 出力から、テストごとの時間(ミリ秒)を読む。遅い順。skip したテストは除く。
pub fn parse_bats_timing(output: &str) -> Vec<SlowTest> {
    let mut rows: Vec<SlowTest> = output
        .lines()
        .filter_map(|line| {
            let c = TIMING.captures(line)?;
            let name = c[1].to_string();
            (!name.contains(" # skip")).then(|| SlowTest {
                name,
                ms: c[2].parse().unwrap_or(0),
            })
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.ms)); // 安定ソート: 同じ時間なら出力の順
    rows
}

fn bats_help() -> &'static str {
    static HELP: OnceLock<String> = OnceLock::new();
    HELP.get_or_init(|| {
        // bats が無い・固まるときは、どのオプションにも対応していない扱い
        crate::exec::run(
            &["bats".into(), "--help".into()],
            Path::new("."),
            std::time::Duration::from_secs(20),
            true,
        )
        .map(|o| o.text)
        .unwrap_or_default()
    })
}

fn bats_command(help: &str, tests: &str, abort: bool, timing: bool) -> Vec<String> {
    let mut cmd = vec!["bats".to_string()];
    if timing && help.contains("--timing") {
        cmd.push("--timing".into());
    }
    if abort {
        cmd.push("--abort".into());
    }
    cmd.push(tests.into());
    cmd
}

impl Runner {
    pub fn pick(choice: RunnerChoice, tests: &Path, root: &Path) -> Runner {
        let choice = match choice {
            RunnerChoice::Auto if tests.extension().is_some_and(|e| e == "bats") => RunnerChoice::Bats,
            RunnerChoice::Auto => RunnerChoice::Ftest,
            c => c,
        };
        match choice {
            RunnerChoice::Bats => Runner::Bats,
            _ => Runner::Ftest { exe: ftest_exe(root) },
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Runner::Bats => "bats",
            Runner::Ftest { .. } => "ftest",
        }
    }

    /// mutant の実行で出力を読むか(false なら捨てる)。
    pub fn capture_mutant(&self) -> bool {
        matches!(self, Runner::Ftest { .. })
    }

    /// テストの起動コマンド。`timing` は bats の `--timing`(対応している bats だけ)。
    pub fn command(&self, tests: &str, abort: bool, timing: bool) -> Vec<String> {
        match self {
            Runner::Bats => bats_command(if timing { bats_help() } else { "" }, tests, abort, timing),
            Runner::Ftest { exe } => {
                let mut cmd = exe.clone();
                if abort {
                    cmd.push("--abort".into());
                }
                cmd.push(tests.into());
                cmd
            }
        }
    }

    /// 最初の失敗でテストを止められるか。
    pub fn supports_abort(&self) -> bool {
        match self {
            Runner::Bats => self.supports_abort_in(bats_help()),
            Runner::Ftest { .. } => true,
        }
    }

    /// `supports_abort` の本体。bats の `--help` の文字列を渡せる(テスト用)。
    fn supports_abort_in(&self, bats_help: &str) -> bool {
        match self {
            Runner::Bats => bats_help.contains("--abort"),
            Runner::Ftest { .. } => true,
        }
    }

    /// ベースラインの結果。None なら失敗(元のテストが通っていない)。それ以外は生き残りの判定の基準。
    pub fn baseline(&self, code: Option<i32>, out: &str) -> Option<Expect> {
        match self {
            Runner::Bats => (code == Some(0)).then_some(Expect::ExitZero),
            Runner::Ftest { .. } => match ftest_summary(out) {
                Some((passed, 0)) if code == Some(0) => Some(Expect::Passed(passed)),
                _ => None,
            },
        }
    }

    pub fn survived(&self, code: i32, out: &str, expect: Expect) -> bool {
        match (self, expect) {
            (Runner::Ftest { .. }, Expect::Passed(n)) => code == 0 && ftest_summary(out) == Some((n, 0)),
            _ => code == 0,
        }
    }

    pub fn parse_timing(&self, out: &str) -> Vec<SlowTest> {
        match self {
            Runner::Bats => parse_bats_timing(out),
            Runner::Ftest { .. } => Vec::new(),
        }
    }
}

fn ftest_exe(root: &Path) -> Vec<String> {
    if root.join("bin/ftest").exists() {
        vec!["bin/ftest".into()]
    } else {
        ["fish", "-c", "ftest $argv", "--"].map(String::from).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK_OUT: &str = "tests/a.fish:\n  PASS  x\n---\nPassed: 53, Failed: 0\n";

    fn ftest() -> Runner {
        Runner::pick(RunnerChoice::Ftest, Path::new("t"), Path::new("/nonexistent"))
    }

    #[test]
    fn ftest_summary_reads_the_last_line_at_line_start() {
        assert_eq!(
            ftest_summary("Passed: 1, Failed: 0\nPassed: 53, Failed: 2\n"),
            Some((53, 2))
        );
        assert_eq!(ftest_summary("no summary"), None);
        assert_eq!(ftest_summary("xPassed: 1, Failed: 0"), None); // 行頭のみ
        assert_eq!(ftest_summary("Passed: 1, Failed: 0 extra"), None); // 行末まで
    }

    #[test]
    fn ftest_baseline_needs_exit0_and_no_failures() {
        let f = ftest();
        assert_eq!(f.baseline(Some(0), OK_OUT), Some(Expect::Passed(53)));
        assert_eq!(f.baseline(Some(1), OK_OUT), None);
        assert_eq!(f.baseline(Some(0), "---\nPassed: 3, Failed: 1\n"), None);
        assert_eq!(f.baseline(Some(0), "no summary"), None);
        assert_eq!(f.baseline(None, OK_OUT), None); // タイムアウト
    }

    #[test]
    fn ftest_survived_compares_the_passed_count_with_the_baseline() {
        let f = ftest();
        for (code, out, want) in [
            (0, OK_OUT, true),                          // ベースラインと一致
            (0, "---\nPassed: 52, Failed: 0\n", false), // 件数が減った(途中で exit 0 など)
            (0, "---\nPassed: 54, Failed: 0\n", false),
            (0, "no summary\n", false), // 集計行なし
            (0, "---\nPassed: 53, Failed: 1\n", false),
            (1, OK_OUT, false),
        ] {
            assert_eq!(f.survived(code, out, Expect::Passed(53)), want, "{code} {out:?}");
        }
    }

    #[test]
    fn bats_survived_is_the_exit_code_only() {
        let b = Runner::Bats;
        assert_eq!(b.baseline(Some(0), ""), Some(Expect::ExitZero));
        assert_eq!(b.baseline(Some(1), ""), None);
        assert_eq!(b.baseline(None, ""), None);
        assert!(b.survived(0, "", Expect::ExitZero) && !b.survived(1, "", Expect::ExitZero));
        assert!(!b.capture_mutant() && ftest().capture_mutant());
    }

    #[test]
    fn ftest_command_uses_bin_ftest_when_the_project_has_one() {
        let dir = tempfile::tempdir().unwrap();
        let f = Runner::pick(RunnerChoice::Ftest, Path::new("tests"), dir.path());
        assert_eq!(
            f.command("tests", false, true),
            ["fish", "-c", "ftest $argv", "--", "tests"]
        );
        assert_eq!(&f.command("tests", true, false)[4..], ["--abort", "tests"]);
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        std::fs::write(dir.path().join("bin/ftest"), "").unwrap();
        let f = Runner::pick(RunnerChoice::Ftest, Path::new("tests"), dir.path());
        assert_eq!(f.command("tests", true, false), ["bin/ftest", "--abort", "tests"]);
        assert!(f.supports_abort());
    }

    #[test]
    fn bats_supports_abort_only_when_help_mentions_it() {
        assert!(Runner::Bats.supports_abort_in("  --abort  Stop after first failure"));
        assert!(!Runner::Bats.supports_abort_in("  --timing  Add timing information"));
        assert!(!Runner::Bats.supports_abort_in(""));
    }

    #[test]
    fn bats_command_adds_timing_only_when_supported_and_abort_when_asked() {
        let help = "Usage: bats\n  --timing  ...\n  --abort  ...\n";
        assert_eq!(bats_command(help, "t", false, false), ["bats", "t"]);
        assert_eq!(bats_command(help, "t", true, false), ["bats", "--abort", "t"]);
        assert_eq!(bats_command(help, "t", false, true), ["bats", "--timing", "t"]);
        assert_eq!(bats_command("", "t", false, true), ["bats", "t"]); // 古い bats は --timing なし
        assert_eq!(
            bats_command(help, "t", true, true),
            ["bats", "--timing", "--abort", "t"]
        );
    }

    #[test]
    fn pick_runner_follows_the_tests_path_unless_told() {
        let root = Path::new("/nonexistent");
        let kind = |c, t: &str| Runner::pick(c, Path::new(t), root).name();
        assert_eq!(kind(RunnerChoice::Auto, "t.bats"), "bats");
        assert_eq!(kind(RunnerChoice::Auto, "tests"), "ftest");
        assert_eq!(kind(RunnerChoice::Bats, "tests"), "bats");
        assert_eq!(kind(RunnerChoice::Ftest, "t.bats"), "ftest");
    }

    #[test]
    fn bats_timing_is_sorted_slowest_first_and_skips_skipped_tests() {
        let out = "1..4\nok 1 fast in 3ms\nnot ok 2 slow one in 120ms\nok 3 skipped # skip reason in 9999ms\n\
                   ok 4 mid in 40ms\nok 5 same in 40ms\nnot a result line\nok 6 no timing\n";
        assert_eq!(
            parse_bats_timing(out),
            [
                SlowTest {
                    name: "slow one".into(),
                    ms: 120
                },
                SlowTest {
                    name: "mid".into(),
                    ms: 40
                },
                SlowTest {
                    name: "same".into(),
                    ms: 40
                }, // 同じ時間なら出力の順
                SlowTest {
                    name: "fast".into(),
                    ms: 3
                },
            ]
        );
        assert!(parse_bats_timing("").is_empty());
        assert!(ftest().parse_timing(out).is_empty()); // ftest は時間を出さない
    }
}
