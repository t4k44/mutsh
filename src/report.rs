//! 結果の表示。人が読む表示と、neovim の quickfix 形式。

use std::fmt::Write;

use crate::store::{Record, Results, Status};

/// Python 版の表示と同じ数の見え方にする(12.0 は "12.0")。
fn f(x: f64) -> String {
    format!("{x:?}")
}

fn paint(color: bool, code: &str, s: &str) -> String {
    if color {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

/// 遅い mutant を、時間の長い順に n 件。テストを回したもの(killed / survived / timeout)だけ。
pub fn slowest_mutants(data: &Results, n: usize) -> Vec<&Record> {
    let mut ran: Vec<&Record> = data
        .mutants
        .iter()
        .filter(|m| matches!(m.status, Status::Killed | Status::Survived | Status::Timeout))
        .collect();
    ran.sort_by(|a, b| b.duration_sec.total_cmp(&a.duration_sec)); // 安定ソート
    ran.truncate(n);
    ran
}

fn status_name(s: Status) -> &'static str {
    match s {
        Status::Killed => "killed",
        Status::Survived => "survived",
        Status::Unviable => "unviable",
        Status::Timeout => "timeout",
        Status::Equivalent => "equivalent",
        Status::Skipped => "skipped",
    }
}

/// 件数・score・時間、生き残りの一覧、(あれば)遅い mutant と遅いテスト。
pub fn render(data: &Results, slowest: usize, color: bool) -> String {
    let (s, mut out) = (&data.summary, String::new());
    let _ = writeln!(
        out,
        "mutants: {}  killed: {}  survived: {}  unviable: {}  timeout: {}  equivalent: {}  skipped: {}",
        s.total, s.killed, s.survived, s.unviable, s.timeout, s.equivalent, s.skipped
    );
    if let Some(score) = s.score {
        let _ = writeln!(
            out,
            "score: {score:?}%   ({}s, baseline {}s)",
            f(data.duration_sec),
            f(data.baseline_sec)
        );
    }
    let t = &data.timing;
    if t.count > 0 {
        let _ = writeln!(
            out,
            "mutant 1件あたり: 平均 {}s / 中央値 {}s / 最大 {}s  ({} 件, 計 {}s)",
            f(t.avg_sec),
            f(t.median_sec),
            f(t.max_sec),
            t.count,
            f(t.total_sec)
        );
    }
    let survivors: Vec<&Record> = data.mutants.iter().filter(|m| m.status == Status::Survived).collect();
    if !survivors.is_empty() {
        let _ = writeln!(out, "\nsurvived ({}):", data.target);
        for m in survivors {
            let _ = writeln!(out, "{:>5}  {:<22} {}", m.line, m.op, paint(color, "2", &m.id));
            let _ = writeln!(out, "       {}", paint(color, "31", &format!("- {}", m.original)));
            let _ = writeln!(out, "       {}", paint(color, "32", &format!("+ {}", m.mutated)));
        }
    }
    if slowest > 0 {
        out += &render_slowest(data, slowest);
    }
    out
}

pub fn render_slowest(data: &Results, n: usize) -> String {
    let mut out = format!("\n遅い mutant(上位 {n}):\n");
    for m in slowest_mutants(data, n) {
        let _ = writeln!(
            out,
            "{:>7.2}  {:<9} {:>5}  {:<22} {}  =>  {}",
            m.duration_sec,
            status_name(m.status),
            m.line,
            m.op,
            m.original,
            m.mutated
        );
    }
    if !data.slow_tests.is_empty() {
        let _ = writeln!(out, "\n遅いテスト(ベースライン、上位 {n}):");
        for t in data.slow_tests.iter().take(n) {
            let _ = writeln!(out, "{:>7}ms  {}", t.ms, t.name);
        }
    }
    out
}

/// `nvim -q (mutsh report --quickfix | psub)` 用。`file:line:col: message`。
pub fn quickfix_lines(data: &Results) -> Vec<String> {
    data.mutants
        .iter()
        .filter(|m| m.status == Status::Survived)
        .map(|m| {
            format!(
                "{}:{}:{}: survived [{}] {}  =>  {}  ({})",
                data.target, m.line, m.col, m.op, m.original, m.mutated, m.id
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::SlowTest;
    use crate::store::{TimingStats, summarize};

    fn rec(id: &str, line: usize, op: &str, status: Status, secs: f64) -> Record {
        Record {
            id: id.into(),
            line,
            col: 3,
            op: op.into(),
            original: "a && b".into(),
            mutated: "a || b".into(),
            status,
            duration_sec: secs,
            note: None,
        }
    }

    fn data(records: Vec<Record>) -> Results {
        Results {
            version: 1,
            target: "x.sh".into(),
            tests: "x.bats".into(),
            summary: summarize(&records),
            duration_sec: 12.0,
            baseline_sec: 0.5,
            timing: TimingStats {
                count: 4,
                total_sec: 4.5,
                avg_sec: 1.12,
                median_sec: 1.0,
                max_sec: 2.0,
            },
            slow_tests: vec![
                SlowTest {
                    name: "遅いテスト".into(),
                    ms: 120,
                },
                SlowTest {
                    name: "速い".into(),
                    ms: 3,
                },
            ],
            mutants: records,
        }
    }

    fn sample() -> Results {
        use Status::*;
        data(vec![
            rec("k1", 2, "and_to_or", Killed, 0.5),
            rec("s1", 5, "test_n_to_z", Survived, 2.0),
            rec("t1", 6, "hang", Timeout, 3.25),
            rec("u1", 7, "syntax", Unviable, 0.01),
            rec("s2", 9, "and_to_or", Survived, 1.0),
            rec("q1", 10, "op", Skipped, 0.0),
        ])
    }

    #[test]
    fn header_lines_use_python_style_numbers() {
        let text = render(&sample(), 0, false);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "mutants: 6  killed: 1  survived: 2  unviable: 1  timeout: 1  equivalent: 0  skipped: 1"
        );
        assert_eq!(lines[1], "score: 50.0%   (12.0s, baseline 0.5s)"); // 12.0 は 12.0 と出す(12 ではなく)
        assert_eq!(
            lines[2],
            "mutant 1件あたり: 平均 1.12s / 中央値 1.0s / 最大 2.0s  (4 件, 計 4.5s)"
        );
    }

    #[test]
    fn score_and_timing_lines_are_left_out_when_there_is_nothing_to_say() {
        let mut d = data(vec![rec("q", 1, "op", Status::Skipped, 0.0)]);
        d.timing.count = 0;
        let text = render(&d, 0, false);
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(!text.contains("score") && !text.contains("survived (")); // 生き残りが無ければ一覧も無い
    }

    #[test]
    fn survivors_are_listed_with_a_diff_and_nothing_else_is() {
        let text = render(&sample(), 0, false);
        let want = "\nsurvived (x.sh):\n    5  test_n_to_z            s1\n       - a && b\n       + a || b\n\
                    \u{20}   9  and_to_or              s2\n       - a && b\n       + a || b\n";
        assert!(text.ends_with(want), "{text}");
        assert!(!text.contains("k1") && !text.contains("t1") && !text.contains("遅い")); // --slowest なしなら出さない
    }

    #[test]
    fn color_is_only_added_when_asked() {
        assert!(!render(&sample(), 0, false).contains('\x1b'));
        let c = render(&sample(), 0, true);
        assert!(
            c.contains("\x1b[31m- a && b\x1b[0m")
                && c.contains("\x1b[32m+ a || b\x1b[0m")
                && c.contains("\x1b[2ms1\x1b[0m")
        );
    }

    #[test]
    fn slowest_lists_only_mutants_whose_tests_ran_slowest_first_and_the_slow_tests() {
        let d = sample();
        let ids: Vec<&str> = slowest_mutants(&d, 10).iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["t1", "s1", "s2", "k1"]); // unviable・skipped は除く
        assert_eq!(slowest_mutants(&d, 2).len(), 2);
        let text = render(&d, 2, false);
        let tail = text.split("\n遅い mutant(上位 2):\n").nth(1).unwrap();
        assert!(tail.starts_with("   3.25  timeout       6  hang"), "{tail}"); // 状態は 9 桁に左寄せ
        assert!(tail.contains("   2.00  survived      5  test_n_to_z"));
        assert!(!tail.contains("k1") && !tail.contains("and_to_or  ")); // 上位 2 件だけ
        assert!(
            tail.contains("遅いテスト(ベースライン、上位 2):\n    120ms  遅いテスト\n      3ms  速い\n"),
            "{tail}"
        );
        let mut no_timing = data(vec![]);
        no_timing.slow_tests.clear();
        assert!(!render(&no_timing, 3, false).contains("遅いテスト(")); // テストの時間が無ければ出さない
    }

    #[test]
    fn slowest_ties_keep_the_original_order() {
        use Status::*;
        let d = data(vec![
            rec("a", 1, "op", Killed, 1.0),
            rec("b", 2, "op", Killed, 1.0),
            rec("c", 3, "op", Survived, 1.0),
        ]);
        let ids: Vec<&str> = slowest_mutants(&d, 3).iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
    }

    #[test]
    fn quickfix_has_one_line_per_survivor_in_file_line_col_format() {
        assert_eq!(
            quickfix_lines(&sample()),
            [
                "x.sh:5:3: survived [test_n_to_z] a && b  =>  a || b  (s1)",
                "x.sh:9:3: survived [and_to_or] a && b  =>  a || b  (s2)",
            ]
        );
        assert!(quickfix_lines(&data(vec![])).is_empty());
    }
}
