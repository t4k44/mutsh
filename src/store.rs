//! 結果 JSON。Python 版の形を土台にしているが、互換にはこだわらない(`version` は Rust 版で数え直す)。

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::backends::SlowTest;
use crate::mutants::Mutant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// テストが失敗した = 検出できた
    Killed,
    /// テストが通った = 検出できなかった
    Survived,
    /// 構文エラーなどで、テストを回すまでもない
    Unviable,
    /// 止まらなかった。検出できた、として数える
    Timeout,
    /// 台帳で、等価と記録した
    Equivalent,
    /// `# mutate: skip` で除外した
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub line: usize,
    pub col: usize,
    pub op: String,
    pub original: String,
    pub mutated: String,
    pub status: Status,
    pub duration_sec: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Record {
    pub fn new(m: &Mutant, status: Status, duration_sec: f64, note: Option<String>) -> Self {
        Record {
            id: m.id.clone(),
            line: m.line,
            col: m.col,
            op: m.op.clone(),
            original: m.original.clone(),
            mutated: m.mutated.clone(),
            status,
            duration_sec,
            note: note.filter(|n| !n.is_empty()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub total: usize,
    pub killed: usize,
    pub survived: usize,
    pub unviable: usize,
    pub timeout: usize,
    pub equivalent: usize,
    pub skipped: usize,
    /// (killed + timeout) / (killed + timeout + survived) の百分率。unviable・equivalent・skipped は除く。対象が無ければ None
    pub score: Option<f64>,
}

pub fn round_to(x: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (x * k).round() / k
}

pub fn summarize(records: &[Record]) -> Summary {
    let n = |s: Status| records.iter().filter(|r| r.status == s).count();
    let (killed, survived, timeout) = (n(Status::Killed), n(Status::Survived), n(Status::Timeout));
    let detected = killed + timeout;
    let denom = detected + survived;
    Summary {
        total: records.len(),
        killed,
        survived,
        unviable: n(Status::Unviable),
        timeout,
        equivalent: n(Status::Equivalent),
        skipped: n(Status::Skipped),
        score: (denom > 0).then(|| round_to(detected as f64 * 100.0 / denom as f64, 1)),
    }
}

/// mutant 1件あたりの時間(テストを回した killed / survived / timeout のみ。秒)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimingStats {
    pub count: usize,
    pub total_sec: f64,
    pub avg_sec: f64,
    pub median_sec: f64,
    pub max_sec: f64,
}

pub fn timing_stats(records: &[Record]) -> TimingStats {
    let mut ds: Vec<f64> = records
        .iter()
        .filter(|r| matches!(r.status, Status::Killed | Status::Survived | Status::Timeout))
        .map(|r| r.duration_sec)
        .collect();
    ds.sort_by(f64::total_cmp);
    let Some(&max) = ds.last() else {
        return TimingStats {
            count: 0,
            total_sec: 0.0,
            avg_sec: 0.0,
            median_sec: 0.0,
            max_sec: 0.0,
        };
    };
    let total: f64 = ds.iter().sum();
    TimingStats {
        count: ds.len(),
        total_sec: round_to(total, 1),
        avg_sec: round_to(total / ds.len() as f64, 2),
        median_sec: round_to(ds[ds.len() / 2], 2),
        max_sec: round_to(max, 2),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Results {
    pub version: u32,
    pub target: String,
    pub tests: String,
    pub summary: Summary,
    pub duration_sec: f64,
    pub baseline_sec: f64,
    pub timing: TimingStats,
    pub slow_tests: Vec<SlowTest>,
    pub mutants: Vec<Record>,
}

pub const VERSION: u32 = 1;

pub struct Run<'a> {
    pub target: &'a str,
    pub tests: &'a str,
    pub records: Vec<Record>,
    pub duration_sec: f64,
    pub baseline_sec: f64,
    pub slow_tests: Vec<SlowTest>,
}

/// 行・列・op の順に並べて書く。置き場所の親ディレクトリ(既定は tests/)が無ければ作る。
pub fn save_results(path: &Path, run: Run) -> Result<Results> {
    let mut records = run.records;
    records.sort_by(|a, b| (a.line, a.col, &a.op).cmp(&(b.line, b.col, &b.op)));
    let data = Results {
        version: VERSION,
        target: run.target.to_string(),
        tests: run.tests.to_string(),
        summary: summarize(&records),
        duration_sec: round_to(run.duration_sec, 1),
        baseline_sec: round_to(run.baseline_sec, 2),
        timing: timing_stats(&records),
        slow_tests: run.slow_tests.into_iter().take(10).collect(),
        mutants: records,
    };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("{} を作れません", dir.display()))?;
    }
    let json = serde_json::to_string_pretty(&data)? + "\n";
    fs::write(path, json).with_context(|| format!("{} に書けません", path.display()))?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, line: usize, col: usize, op: &str, status: Status, secs: f64) -> Record {
        Record {
            id: id.into(),
            line,
            col,
            op: op.into(),
            original: "日本語 && x".into(),
            mutated: "日本語 || x".into(),
            status,
            duration_sec: secs,
            note: None,
        }
    }

    fn recs(statuses: &[Status]) -> Vec<Record> {
        statuses
            .iter()
            .enumerate()
            .map(|(i, &s)| rec(&format!("m{i}"), i + 1, 1, "op", s, 1.0))
            .collect()
    }

    #[test]
    fn score_counts_timeouts_as_detected_and_ignores_the_rest() {
        use Status::*;
        let s = summarize(&recs(&[
            Killed, Killed, Timeout, Survived, Unviable, Equivalent, Skipped, Skipped,
        ]));
        assert_eq!(
            (
                s.total,
                s.killed,
                s.survived,
                s.unviable,
                s.timeout,
                s.equivalent,
                s.skipped
            ),
            (8, 2, 1, 1, 1, 1, 2)
        );
        assert_eq!(s.score, Some(75.0)); // (2 + 1) / (2 + 1 + 1)
        assert_eq!(summarize(&recs(&[Killed, Survived, Survived])).score, Some(33.3)); // 小数 1 桁
        assert_eq!(summarize(&recs(&[Unviable, Equivalent, Skipped])).score, None); // 対象が無い
        assert_eq!(summarize(&[]).score, None);
    }

    #[test]
    fn timing_covers_only_mutants_whose_tests_ran() {
        use Status::*;
        let mk = |s, d| rec("x", 1, 1, "op", s, d);
        let t = timing_stats(&[
            mk(Killed, 1.0),
            mk(Survived, 3.0),
            mk(Timeout, 2.0),
            mk(Unviable, 99.0),
            mk(Skipped, 0.0),
        ]);
        assert_eq!(
            (t.count, t.total_sec, t.avg_sec, t.median_sec, t.max_sec),
            (3, 6.0, 2.0, 2.0, 3.0)
        );
        let e = timing_stats(&[mk(Unviable, 5.0)]);
        assert_eq!(
            (e.count, e.total_sec, e.avg_sec, e.median_sec, e.max_sec),
            (0, 0.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(timing_stats(&[mk(Killed, 1.0), mk(Killed, 2.0)]).median_sec, 2.0); // 偶数件は、上側の真ん中
    }

    #[test]
    fn round_to_rounds_half_away_from_zero_at_the_given_digit() {
        assert_eq!(
            (
                round_to(66.666, 1),
                round_to(0.3456, 2),
                round_to(12.0, 1),
                round_to(0.0004, 3)
            ),
            (66.7, 0.35, 12.0, 0.0)
        );
    }

    #[test]
    fn save_results_sorts_creates_parents_and_writes_readable_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/er/r.json"); // 親が無くても作る
        let mut with_note = rec("c", 2, 1, "a_op", Status::Skipped, 0.0);
        with_note.note = Some("理由".into());
        let slow: Vec<SlowTest> = (0..12)
            .map(|i| SlowTest {
                name: format!("t{i}"),
                ms: 100 - i,
            })
            .collect();
        let data = save_results(
            &path,
            Run {
                target: "x.sh",
                tests: "x.bats",
                records: vec![
                    rec("d", 5, 1, "b", Status::Survived, 1.23456),
                    with_note,
                    rec("b", 2, 1, "b_op", Status::Killed, 0.5),
                    rec("a", 2, 1, "a_op", Status::Killed, 0.5),
                    rec("e", 1, 9, "z", Status::Timeout, 2.0),
                ],
                duration_sec: 12.345,
                baseline_sec: 0.12345,
                slow_tests: slow,
            },
        )
        .unwrap();
        // 行・列・op の順。同じ位置で同じ op のもの(c と a)は、入力の順のまま
        let ids: Vec<&str> = data.mutants.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["e", "c", "a", "b", "d"]);
        assert_eq!((data.version, data.duration_sec, data.baseline_sec), (1, 12.3, 0.12));
        assert_eq!(data.slow_tests.len(), 10); // 上位 10 件

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.ends_with("}\n") && text.contains("日本語 && x"), "{text}"); // 日本語はそのまま
        assert_eq!(serde_json::from_str::<Results>(&text).unwrap(), data); // 読み戻せる
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["mutants"][1]["note"], "理由");
        assert!(v["mutants"][0].get("note").is_none(), "note が無ければ書かない");
        assert_eq!(v["mutants"][4]["status"], "survived"); // 小文字
        assert_eq!(v["summary"]["score"], 75.0); // (killed 2 + timeout 1) / (… + survived 1)
    }

    #[test]
    fn record_new_copies_the_mutant_and_drops_an_empty_note() {
        let m = Mutant {
            id: "i".into(),
            line: 3,
            col: 4,
            op: "o".into(),
            original: "a".into(),
            mutated: "b".into(),
            start: 0,
            end: 1,
            repl: "b".into(),
            skip: None,
            jq: None,
        };
        let r = Record::new(&m, Status::Skipped, 0.0, Some(String::new()));
        assert_eq!(
            (
                r.id.as_str(),
                r.line,
                r.col,
                r.op.as_str(),
                r.original.as_str(),
                r.mutated.as_str()
            ),
            ("i", 3, 4, "o", "a", "b")
        );
        assert_eq!(r.note, None);
        assert_eq!(
            Record::new(&m, Status::Skipped, 0.0, Some("x".into())).note.as_deref(),
            Some("x")
        );
    }
}
