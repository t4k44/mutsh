//! `run` の振り分け: 台帳(等価)/ pragma(skip)/ 前回の結果から引き継ぐ / 今回回す。

use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use crate::mutants::Mutant;
use crate::store::{Ledger, Record, Results, Status};

/// `--lines` の範囲(1 始まり、両端を含む)。`42` または `100-150`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub from: usize,
    pub to: usize,
}

impl LineRange {
    pub fn contains(self, line: usize) -> bool {
        (self.from..=self.to).contains(&line)
    }
}

impl FromStr for LineRange {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let num = |t: &str| -> Result<usize, String> {
            match t.trim().parse::<usize>() {
                Ok(n) if n >= 1 => Ok(n),
                _ => Err(format!("行番号は 1 以上の整数です: {t:?}")),
            }
        };
        // `100-` は `100` と同じ(Python 版と同じ)
        let (a, b) = s
            .split_once('-')
            .map_or((s, s), |(a, b)| (a, if b.trim().is_empty() { a } else { b }));
        let (from, to) = (num(a)?, num(b)?);
        if from > to {
            return Err(format!("範囲が逆です: {s:?}(小さい方を先に)"));
        }
        Ok(LineRange { from, to })
    }
}

#[derive(Debug)]
pub struct Plan {
    /// 回さずに結果が決まるもの: 台帳(equivalent)、pragma(skipped)、前回から引き継いだもの
    pub records: Vec<Record>,
    /// 今回回す mutant
    pub todo: Vec<Mutant>,
    /// 前回の結果から引き継いだ件数
    pub carried: usize,
    /// 前回の結果にあって、今回は作られなかった mutant(行が変わった、など)の件数
    pub stale: usize,
}

/// 再実行しない状態(検出できた/構文エラー)。survived は何度でも回す。
fn is_done(s: Status) -> bool {
    matches!(s, Status::Killed | Status::Timeout | Status::Unviable)
}

/// 台帳と pragma から毎回作り直す状態。前回の結果から引き継がない。
fn is_derived(s: Status) -> bool {
    matches!(s, Status::Equivalent | Status::Skipped)
}

/// 振り分けの優先順位は、台帳 > pragma > 前回の結果の引き継ぎ > 今回回す。
///
/// - `lines` があれば、その範囲の mutant だけを回す。範囲の外は、前回の結果があれば引き継ぐ(なければ載せない)。
/// - `rerun` なら、前回 killed / timeout / unviable のものを引き継ぎ、survived と新しい mutant だけ回す。
/// - 引き継ぐときは、行・列だけ最新にする(ID は行番号を含まないので、行がずれても追える)。
pub fn plan(all: &[Mutant], ledger: &Ledger, prev: Option<&Results>, rerun: bool, lines: Option<LineRange>) -> Plan {
    let eq: HashMap<&str, &str> = ledger
        .equivalent
        .iter()
        .map(|e| (e.id.as_str(), e.reason.as_str()))
        .collect();
    let prev_by_id: HashMap<&str, &Record> =
        prev.map_or_else(HashMap::new, |r| r.mutants.iter().map(|m| (m.id.as_str(), m)).collect());
    let current: HashSet<&str> = all.iter().map(|m| m.id.as_str()).collect();
    let stale = prev_by_id.keys().filter(|id| !current.contains(*id)).count();

    let (mut records, mut todo, mut carried) = (Vec::new(), Vec::new(), 0);
    for m in all {
        let selected = lines.is_none_or(|r| r.contains(m.line));
        let p = prev_by_id.get(m.id.as_str()).filter(|p| !is_derived(p.status));
        if let Some(reason) = eq.get(m.id.as_str()) {
            records.push(Record::new(m, Status::Equivalent, 0.0, Some(reason.to_string())));
        } else if let Some(reason) = &m.skip {
            records.push(Record::new(m, Status::Skipped, 0.0, Some(reason.clone())));
        } else if let Some(p) = p.filter(|p| !selected || (rerun && is_done(p.status))) {
            records.push(Record {
                line: m.line,
                col: m.col,
                ..(*p).clone()
            });
            carried += 1;
        } else if selected {
            todo.push(m.clone());
        }
    }
    Plan {
        records,
        todo,
        carried,
        stale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{LedgerEntry, TimingStats, summarize};

    fn mutant(id: &str, line: usize, skip: Option<&str>) -> Mutant {
        Mutant {
            id: id.into(),
            line,
            col: 7,
            op: "op".into(),
            original: "a".into(),
            mutated: "b".into(),
            start: 0,
            end: 1,
            repl: "b".into(),
            skip: skip.map(String::from),
            jq: None,
        }
    }

    fn rec(id: &str, line: usize, status: Status) -> Record {
        Record {
            id: id.into(),
            line,
            col: 1,
            op: "op".into(),
            original: "a".into(),
            mutated: "b".into(),
            status,
            duration_sec: 1.5,
            note: None,
        }
    }

    fn results(records: Vec<Record>) -> Results {
        Results {
            version: 1,
            target: "x.sh".into(),
            tests: "x.bats".into(),
            summary: summarize(&records),
            duration_sec: 1.0,
            baseline_sec: 0.1,
            timing: TimingStats {
                count: 0,
                total_sec: 0.0,
                avg_sec: 0.0,
                median_sec: 0.0,
                max_sec: 0.0,
            },
            slow_tests: vec![],
            mutants: records,
        }
    }

    fn ledger(ids: &[&str]) -> Ledger {
        Ledger {
            version: 1,
            equivalent: ids
                .iter()
                .map(|id| LedgerEntry {
                    id: (*id).into(),
                    target: "x.sh".into(),
                    line: 1,
                    op: "op".into(),
                    original: "a".into(),
                    mutated: "b".into(),
                    reason: format!("{id} の理由"),
                })
                .collect(),
        }
    }

    fn ids(ms: &[Mutant]) -> Vec<&str> {
        ms.iter().map(|m| m.id.as_str()).collect()
    }

    fn statuses(p: &Plan) -> Vec<(&str, Status)> {
        let mut v: Vec<_> = p.records.iter().map(|r| (r.id.as_str(), r.status)).collect();
        v.sort_by_key(|(id, _)| *id);
        v
    }

    #[test]
    fn line_range_parses_like_the_python_version_but_rejects_nonsense() {
        let r = |s: &str| s.parse::<LineRange>();
        assert_eq!(r("42"), Ok(LineRange { from: 42, to: 42 }));
        assert_eq!(r("100-150"), Ok(LineRange { from: 100, to: 150 }));
        assert_eq!(r("100-"), Ok(LineRange { from: 100, to: 100 })); // Python 版と同じ
        assert_eq!(r(" 3 - 5 "), Ok(LineRange { from: 3, to: 5 }));
        for bad in ["", "abc", "0", "1-0", "5-3", "-3", "1-x", "1.5", "-"] {
            assert!(r(bad).is_err(), "{bad:?}");
        }
        assert!(r("5-3").unwrap_err().contains("逆"));
        let range = LineRange { from: 3, to: 5 };
        assert_eq!(
            [2, 3, 4, 5, 6].map(|l| range.contains(l)),
            [false, true, true, true, false]
        );
    }

    #[test]
    fn without_a_previous_result_everything_runs_except_ledger_and_pragma() {
        let all = [
            mutant("a", 1, None),
            mutant("b", 2, Some("理由")),
            mutant("c", 3, None),
            mutant("d", 4, Some("")),
        ];
        let p = plan(&all, &ledger(&["c"]), None, false, None);
        assert_eq!(ids(&p.todo), ["a"]);
        assert_eq!(
            statuses(&p),
            [
                ("b", Status::Skipped),
                ("c", Status::Equivalent),
                ("d", Status::Skipped)
            ]
        );
        let note = |id: &str| p.records.iter().find(|r| r.id == id).unwrap().note.clone();
        assert_eq!(
            (note("b"), note("c"), note("d")),
            (Some("理由".into()), Some("c の理由".into()), None)
        ); // 空の理由は note なし
        assert_eq!((p.carried, p.stale), (0, 0));
    }

    #[test]
    fn ledger_wins_over_pragma() {
        let p = plan(&[mutant("a", 1, Some("pragma"))], &ledger(&["a"]), None, false, None);
        assert_eq!(statuses(&p), [("a", Status::Equivalent)]);
        assert!(p.todo.is_empty());
    }

    #[test]
    fn rerun_carries_done_results_and_reruns_survivors_and_new_mutants() {
        let all: Vec<Mutant> = ["k", "t", "u", "s", "new"]
            .iter()
            .enumerate()
            .map(|(i, id)| mutant(id, 10 + i, None))
            .collect();
        let prev = results(vec![
            rec("k", 1, Status::Killed),
            rec("t", 2, Status::Timeout),
            rec("u", 3, Status::Unviable),
            rec("s", 4, Status::Survived),
            rec("gone", 5, Status::Killed),
        ]);
        let p = plan(&all, &Ledger::default(), Some(&prev), true, None);
        assert_eq!(ids(&p.todo), ["s", "new"]); // survived は何度でも回す
        assert_eq!(
            statuses(&p),
            [("k", Status::Killed), ("t", Status::Timeout), ("u", Status::Unviable)]
        );
        assert_eq!((p.carried, p.stale), (3, 1)); // gone は stale
        // 引き継ぐのは、行・列だけ最新にした前回の結果
        let k = p.records.iter().find(|r| r.id == "k").unwrap();
        assert_eq!((k.line, k.col, k.duration_sec), (10, 7, 1.5));
    }

    #[test]
    fn without_rerun_or_lines_a_previous_result_is_not_used() {
        let prev = results(vec![rec("a", 1, Status::Killed)]);
        let p = plan(&[mutant("a", 1, None)], &Ledger::default(), Some(&prev), false, None);
        assert_eq!((ids(&p.todo), p.carried), (vec!["a"], 0));
    }

    #[test]
    fn derived_statuses_are_never_carried() {
        // 前回は等価/skip だったが、台帳からも pragma からも外れた: もう一度回す
        let prev = results(vec![rec("e", 1, Status::Equivalent), rec("s", 2, Status::Skipped)]);
        let p = plan(
            &[mutant("e", 1, None), mutant("s", 2, None)],
            &Ledger::default(),
            Some(&prev),
            true,
            None,
        );
        assert_eq!((ids(&p.todo), p.carried, p.records.len()), (vec!["e", "s"], 0, 0));
        // 範囲の外でも同じ
        let p = plan(
            &[mutant("e", 1, None)],
            &Ledger::default(),
            Some(&prev),
            false,
            Some("5-9".parse().unwrap()),
        );
        assert_eq!((p.todo.len(), p.carried, p.records.len()), (0, 0, 0));
    }

    #[test]
    fn lines_runs_only_the_range_and_keeps_the_rest_from_the_previous_result() {
        let all: Vec<Mutant> = (1..=6).map(|l| mutant(&format!("m{l}"), l, None)).collect();
        let prev = results(vec![
            rec("m1", 1, Status::Survived), // 範囲の外: survived でも引き継ぐ
            rec("m2", 2, Status::Killed),
            rec("m4", 4, Status::Killed), // 範囲の中だが、rerun ではないので回しなおす
        ]);
        let range = Some("3-4".parse().unwrap());
        let p = plan(&all, &Ledger::default(), Some(&prev), false, range);
        assert_eq!(ids(&p.todo), ["m3", "m4"]);
        assert_eq!(statuses(&p), [("m1", Status::Survived), ("m2", Status::Killed)]);
        // 前回の結果が無ければ、範囲の外は載せない
        let p = plan(&all, &Ledger::default(), None, false, range);
        assert_eq!((ids(&p.todo), p.records.len()), (vec!["m3", "m4"], 0));
    }

    #[test]
    fn lines_and_rerun_together() {
        let all: Vec<Mutant> = (1..=4).map(|l| mutant(&format!("m{l}"), l, None)).collect();
        let prev = results(vec![
            rec("m1", 1, Status::Survived),
            rec("m2", 2, Status::Killed),
            rec("m3", 3, Status::Killed),
            rec("m4", 4, Status::Survived),
        ]);
        let p = plan(
            &all,
            &Ledger::default(),
            Some(&prev),
            true,
            Some("2-3".parse().unwrap()),
        );
        // m1(範囲外・survived): 引き継ぐ / m2・m3(範囲内・killed): rerun なので引き継ぐ / m4(範囲外): 引き継ぐ
        assert_eq!(
            statuses(&p),
            [
                ("m1", Status::Survived),
                ("m2", Status::Killed),
                ("m3", Status::Killed),
                ("m4", Status::Survived)
            ]
        );
        assert!(p.todo.is_empty());
        // 範囲内の survived だけが回る
        let prev = results(vec![rec("m2", 2, Status::Survived), rec("m3", 3, Status::Killed)]);
        let p = plan(
            &all,
            &Ledger::default(),
            Some(&prev),
            true,
            Some("2-3".parse().unwrap()),
        );
        assert_eq!(ids(&p.todo), ["m2"]);
    }
}
