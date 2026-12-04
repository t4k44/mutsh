//! mutant の生成。演算子は rules JSON(データ)として持ち、コードには書かない。
//!
//! mutant は「範囲指定(start, end, repl)」で表す。行をまたぐ jq プログラムや文字列にも使えるようにするため。
//! `start` / `end` は text の**バイト**位置(Python 版は文字位置)。`col` だけは文字単位(1 始まり)で持つ。

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::LazyLock;

use anyhow::Result;
use clap::ValueEnum;
use regex::Regex;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};

use crate::lang::Lang;
use crate::rules::Rules;
use crate::syntax::{self, Comment, JqProgram, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Strings {
    /// 文字列は変異しない(既定)
    None,
    /// URL・キー・書式など、外部コマンドに渡す文字列
    Data,
    /// data に加えて、echo / printf のメッセージ
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum JqMode {
    /// jq のプログラムは変異しない(既定)
    Skip,
    /// jq 用の演算子を、プログラムの中だけに当てる
    Ops,
}

/// mutant の作り方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenOptions {
    /// 演算子ごとに最初の1か所だけ(mutate.fish 互換)
    pub first_only: bool,
    /// `# mutate: skip` を有効にする
    pub pragma: bool,
    pub strings: Strings,
    pub jq: JqMode,
}

impl Default for GenOptions {
    fn default() -> Self {
        Self {
            first_only: false,
            pragma: true,
            strings: Strings::None,
            jq: JqMode::Skip,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    pub id: String,
    /// 1 始まり(変更が始まる行)
    pub line: usize,
    /// 1 始まり、文字単位。文の削除は行頭(1)
    pub col: usize,
    pub op: String,
    /// 表示用(その行の前後の空白を除いたもの)
    pub original: String,
    /// 表示用(変異後のその行)
    pub mutated: String,
    /// text[start..end] を repl に置き換える(バイト位置)
    pub start: usize,
    pub end: usize,
    pub repl: String,
    /// `# mutate: skip` で除外された場合の理由(空文字は理由なし)。None なら対象
    pub skip: Option<String>,
    /// jq プログラムの中の変異なら、そのプログラム(構文チェック用)
    pub jq: Option<JqProgram>,
}

impl Mutant {
    pub fn apply(&self, text: &str) -> String {
        format!("{}{}{}", &text[..self.start], self.repl, &text[self.end..])
    }
}

// ---- pragma

static PRAGMA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#\s*mutate:\s*(skip-start|skip-end|skip)\b[ \t]*(.*)$").unwrap());

/// `# mutate: skip-start` / `skip-end` の対応が取れていない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PragmaError(pub String);

impl fmt::Display for PragmaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PragmaError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PragmaKind {
    Skip,
    SkipStart,
    SkipEnd,
}

#[derive(Debug, Clone)]
struct Pragma {
    kind: PragmaKind,
    reason: String,
    /// コメントだけの行か(false なら行末のコメント)
    standalone: bool,
    /// 行頭からのバイト位置
    col: usize,
}

fn line_starts(lines: &[&str]) -> Vec<usize> {
    let mut pos = 0;
    lines
        .iter()
        .map(|l| {
            let start = pos;
            pos += l.len() + 1;
            start
        })
        .collect()
}

/// pos がある行の番号(1 始まり)。
fn line_of(line_starts: &[usize], pos: usize) -> usize {
    line_starts.partition_point(|&s| s <= pos)
}

/// 構文木の comment ノードから pragma を集める(文字列・here-doc・jq の中の `# mutate:` は拾わない)。
fn pragmas(text: &str, comments: &[Comment], line_starts: &[usize]) -> HashMap<usize, Pragma> {
    let mut out = HashMap::new();
    for c in comments {
        let Some(m) = PRAGMA.captures(&text[c.start..c.end]) else {
            continue;
        };
        let no = line_of(line_starts, c.start);
        let ls = line_starts[no - 1];
        let kind = match &m[1] {
            "skip-start" => PragmaKind::SkipStart,
            "skip-end" => PragmaKind::SkipEnd,
            _ => PragmaKind::Skip,
        };
        let standalone = text[ls..c.start].trim().is_empty();
        out.insert(
            no,
            Pragma {
                kind,
                reason: m[2].trim().to_string(),
                standalone,
                col: c.start - ls,
            },
        );
    }
    out
}

fn scan(lines: &[&str], pragmas: &HashMap<usize, Pragma>) -> Result<BTreeMap<usize, String>, PragmaError> {
    let mut skipped = BTreeMap::new();
    let mut pending: Option<String> = None;
    let mut block: Option<(usize, String)> = None; // (開始行, 理由)
    for (i, line) in lines.iter().enumerate() {
        let no = i + 1;
        let stripped = line.trim();
        let pr = pragmas.get(&no);
        match (pr.map(|p| p.kind), &block) {
            (Some(PragmaKind::SkipStart), Some((from, _))) => {
                return Err(PragmaError(format!(
                    "{no} 行目: skip-start が入れ子です({from} 行目から開いたまま)"
                )));
            }
            (Some(PragmaKind::SkipStart), None) => block = Some((no, pr.unwrap().reason.clone())),
            (Some(PragmaKind::SkipEnd), None) => {
                return Err(PragmaError(format!(
                    "{no} 行目: skip-end に対応する skip-start がありません"
                )));
            }
            (Some(PragmaKind::SkipEnd), Some(_)) => block = None,
            (_, Some((_, reason))) => {
                skipped.insert(no, reason.clone());
            }
            (Some(PragmaKind::Skip), None) => {
                let pr = pr.unwrap();
                if pr.standalone {
                    pending = Some(pr.reason.clone());
                } else {
                    skipped.insert(no, pr.reason.clone());
                }
            }
            (None, None) if !stripped.is_empty() && !stripped.starts_with('#') => {
                if let Some(reason) = pending.take() {
                    skipped.insert(no, reason);
                }
            }
            (None, None) => {}
        }
    }
    match block {
        Some((from, _)) => Err(PragmaError(format!(
            "{from} 行目: skip-start に対応する skip-end がありません"
        ))),
        None => Ok(skipped),
    }
}

/// `# mutate: skip` で除外する行を集める。行番号(1 始まり) -> 理由(なければ空文字)。
///
/// - 行末の `cmd  # mutate: skip 理由`  : その行
/// - コメントだけの行 `# mutate: skip`   : 次のコード行(空行とコメントは飛ばす)
/// - `# mutate: skip-start` 〜 `# mutate: skip-end` : 間の全行
pub fn scan_pragmas(text: &str, comments: &[Comment]) -> Result<BTreeMap<usize, String>, PragmaError> {
    let lines: Vec<&str> = text.split('\n').collect();
    scan(&lines, &pragmas(text, comments, &line_starts(&lines)))
}

// ---- ID

/// 行番号を含まない ID。行がずれても同じ mutant を追える。
///
/// `stripped`: 元の行(前後の空白を除く) / `occurrence`: その行の中で何番目の出現か /
/// `nth_same_line`: 同じ内容の行がそれ以前に何回出てきたか。Python 版と同じ(sha1 の先頭 10 桁)。
pub fn mutant_id(target: &str, op: &str, stripped: &str, occurrence: usize, nth_same_line: usize) -> String {
    let key = [
        target,
        op,
        stripped,
        &occurrence.to_string(),
        &nth_same_line.to_string(),
    ]
    .join("\0");
    Sha1::digest(key.as_bytes())
        .iter()
        .take(5)
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ---- 生成

/// 重なりを許して、見つかった位置(バイト)を全部返す。Python 版の `_find_all` と同じ(1 文字ずつ進める)。
fn find_all(line: &str, old: &str) -> Vec<usize> {
    let mut out = Vec::new();
    if old.is_empty() {
        return out;
    }
    let mut start = 0;
    while let Some(i) = line[start..].find(old) {
        let at = start + i;
        out.push(at);
        start = at + line[at..].chars().next().map_or(1, char::len_utf8);
    }
    out
}

static JQ_INT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[0-9]+\b").unwrap());

/// 文字列と jq の mutant の候補。
struct Cand {
    start: usize,
    op: String,
    end: usize,
    repl: String,
    jq: Option<JqProgram>,
}

/// 行番号 -> 候補(start 順)。
fn span_candidates(
    text: &str,
    rules: &Rules,
    info: &syntax::Analysis,
    opts: &GenOptions,
    line_starts: &[usize],
) -> HashMap<usize, Vec<Cand>> {
    let mut out: HashMap<usize, Vec<Cand>> = HashMap::new();
    let mut add = |op: &str, start: usize, end: usize, repl: String, jq: Option<&JqProgram>| {
        let cand = Cand {
            start,
            op: op.to_string(),
            end,
            repl,
            jq: jq.cloned(),
        };
        out.entry(line_of(line_starts, start)).or_default().push(cand);
    };

    let sr = &rules.strings;
    if opts.strings != Strings::None {
        for f in &info.fragments {
            // `$name` の直後で名前が伸びないように
            let lead = if f.after_var {
                format!("-{}", sr.marker)
            } else {
                sr.marker.clone()
            };
            match f.kind {
                // 部分一致のテストでも検出できるよう、全文を置き換える
                Kind::Message if opts.strings == Strings::All => add(&sr.message_name, f.start, f.end, lead, None),
                Kind::Message => {}
                Kind::Data => {
                    let repl = format!("{lead}{}{}", &text[f.start..f.end], sr.marker);
                    add(&sr.wrap_name, f.start, f.end, repl, None);
                }
            }
        }
    }

    if opts.jq == JqMode::Ops {
        let jr = &rules.jq;
        for prog in &info.jq_programs {
            let src = &text[prog.start..prog.end];
            let (mask, frags) = syntax::jq_scan(src);
            let is_code = |i: usize, n: usize| !mask[i..i + n].iter().any(|&m| m);

            for r in &jr.replace {
                for i in find_all(src, &r.old) {
                    if is_code(i, r.old.len()) {
                        add(
                            &r.name,
                            prog.start + i,
                            prog.start + i + r.old.len(),
                            r.new.clone(),
                            Some(prog),
                        );
                    }
                }
            }
            for m in JQ_INT.find_iter(src) {
                if !is_code(m.start(), m.len()) {
                    continue;
                }
                // i64 に収まらない数は対象にしない(Python 版は任意精度だった)
                let Ok(n) = m.as_str().parse::<i64>() else { continue };
                for (name, delta) in &jr.ints {
                    // 0 の -1 だけが負になる
                    if let Some(v) = n.checked_add(*delta).filter(|v| *v >= 0) {
                        add(
                            name,
                            prog.start + m.start(),
                            prog.start + m.end(),
                            v.to_string(),
                            Some(prog),
                        );
                    }
                }
            }
            for &(fs, fe) in &frags {
                if fe > fs {
                    let repl = format!("{}{}{}", jr.marker, &src[fs..fe], jr.marker);
                    add(&jr.string_wrap_name, prog.start + fs, prog.start + fe, repl, Some(prog));
                }
            }
        }
    }
    for items in out.values_mut() {
        items.sort_by_key(|c| c.start); // 安定ソート: 同じ位置なら追加した順
    }
    out
}

/// 最初の行(改行の手前まで)。CRLF の行末の `\r` は改行の一部として含めない。
fn first_line(s: &str) -> &str {
    let line = s.split('\n').next().unwrap_or_default();
    line.strip_suffix('\r').unwrap_or(line)
}

/// text の全行から mutant を作る。`opts.first_only` なら bash の演算子ごとに最初の1か所だけ(mutate.fish 互換)。
///
/// pragma が有効なら、`# mutate: skip` の行の mutant には skip(理由)が入る(作るが、実行しない)。
/// 行末の pragma コメントは変異の前に取り除いて考えるので、pragma の付け外しで ID は変わらない。
/// jq のプログラムの中には、bash 用の演算子を当てない(`jq=ops` のときは jq 用の演算子を当てる)。
pub fn generate(text: &str, target: &str, rules: &Rules, lang: Lang, opts: &GenOptions) -> Result<Vec<Mutant>> {
    let raw_lines: Vec<&str> = text.split('\n').collect();
    let starts = line_starts(&raw_lines);
    let info = lang.analyze(text, rules)?;
    let mut cands = span_candidates(text, rules, &info, opts, &starts);
    let (skips, pragmas) = if opts.pragma {
        let pragmas = pragmas(text, &info.comments, &starts);
        (scan(&raw_lines, &pragmas)?, pragmas)
    } else {
        Default::default()
    };

    let mut mutants = Vec::new();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (i, raw) in raw_lines.iter().enumerate() {
        // CRLF の行末の `\r` は改行の一部として扱う(Python 版は読むときに LF へ変換していた。こちらは元のまま保つ)
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let lineno = i + 1;
        let ls = starts[i];
        // 行末の pragma コメントは変異の前に取り除く
        let cut = pragmas.get(&lineno).filter(|p| !p.standalone).map(|p| p.col);
        let line = cut.map_or(raw, |c| raw[..c].trim_end());
        let stripped = line.trim();
        if rules.skip_line.iter().any(|p| p.is_match(stripped)) {
            continue;
        }
        let nth = *seen.entry(stripped).and_modify(|n| *n += 1).or_insert(0);

        // (op, start, end, repl, jq)
        let mut items: Vec<Cand> = Vec::new();
        for r in &rules.replace {
            let mut positions: Vec<usize> = find_all(line, &r.old)
                .into_iter()
                .filter(|p| !info.in_jq(ls + p))
                .collect();
            if opts.first_only {
                positions.truncate(1);
            }
            items.extend(positions.into_iter().map(|pos| Cand {
                start: ls + pos,
                op: r.name.clone(),
                end: ls + pos + r.old.len(),
                repl: r.new.clone(),
                jq: None,
            }));
        }
        if rules.delete.pattern.is_match(stripped) && !info.in_jq(ls) {
            items.push(Cand {
                start: ls,
                op: rules.delete.name.clone(),
                end: ls + line.len(),
                repl: rules.delete.with.clone(),
                jq: None,
            });
        }
        items.extend(cands.remove(&lineno).unwrap_or_default());

        let mut occ_by_op: HashMap<String, usize> = HashMap::new();
        for c in items {
            let occ = *occ_by_op.entry(c.op.clone()).and_modify(|n| *n += 1).or_insert(0);
            // 変異後の、その行(start は同じ行にあるので、先頭から start までに改行は無い)
            let head = &text[ls..c.start];
            let after = match c.repl.split_once('\n') {
                Some((first, _)) => format!("{head}{}", first.strip_suffix('\r').unwrap_or(first)),
                None => format!("{head}{}{}", c.repl, first_line(&text[c.end..])),
            };
            let after = match cut {
                Some(cut) => after.strip_suffix(&raw[cut..]).unwrap_or(&after).to_string(),
                None => after,
            };
            mutants.push(Mutant {
                id: mutant_id(target, &c.op, stripped, occ, nth),
                line: lineno,
                col: head.chars().count() + 1,
                op: c.op,
                original: stripped.to_string(),
                mutated: after.trim().to_string(),
                start: c.start,
                end: c.end,
                repl: c.repl,
                skip: skips.get(&lineno).cloned(),
                jq: c.jq,
            });
        }
    }
    Ok(mutants)
}

// ---- 照合用

/// 照合用の、標準の組み合わせ。名前と中身は Python 版の `tools/dump_mutants.py` の COMBOS と同じにする。
pub fn combos() -> Vec<(&'static str, GenOptions)> {
    let d = GenOptions::default();
    vec![
        ("default", d),
        ("first_only", GenOptions { first_only: true, ..d }),
        ("no_pragma", GenOptions { pragma: false, ..d }),
        (
            "strings_data",
            GenOptions {
                strings: Strings::Data,
                ..d
            },
        ),
        (
            "strings_all",
            GenOptions {
                strings: Strings::All,
                ..d
            },
        ),
        ("jq_ops", GenOptions { jq: JqMode::Ops, ..d }),
        (
            "strings_all+jq_ops",
            GenOptions {
                strings: Strings::All,
                jq: JqMode::Ops,
                ..d
            },
        ),
    ]
}

/// Python 版の `tools/dump_mutants.py` と同じ形の JSON。位置は文字単位。pragma の誤りは `{"error": ...}`。
pub fn dump_json(text: &str, lang: Lang, result: Result<Vec<Mutant>>) -> Result<Value> {
    let ms = match result {
        Ok(ms) => ms,
        Err(e) => return e.downcast::<PragmaError>().map(|pe| json!({"error": pe.0})),
    };
    let b2c = syntax::byte_to_char(text);
    let jq = |p: &Option<JqProgram>| {
        p.as_ref().map_or(
            Value::Null,
            |p| json!({"start": b2c[p.start], "end": b2c[p.end], "variables": p.variables}),
        )
    };
    Ok(json!({
        "lang": lang.name(),
        "mutants": ms.iter().map(|m| json!({
            "id": m.id, "line": m.line, "col": m.col, "op": m.op,
            "original": m.original, "mutated": m.mutated,
            "start": b2c[m.start], "end": b2c[m.end], "repl": m.repl,
            "skip": m.skip, "jq": jq(&m.jq),
        })).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules;

    static RULES: LazyLock<Rules> = LazyLock::new(|| rules::load(None, Lang::Bash).unwrap());

    fn mutants_with(text: &str, opts: GenOptions) -> Vec<Mutant> {
        generate(text, "x.sh", &RULES, Lang::Bash, &opts).unwrap()
    }

    fn mutants_of(text: &str) -> Vec<Mutant> {
        mutants_with(text, GenOptions::default())
    }

    fn of_op<'a>(ms: &'a [Mutant], op: &str) -> Vec<&'a Mutant> {
        ms.iter().filter(|m| m.op == op).collect()
    }

    fn op_names(ms: &[Mutant]) -> Vec<&str> {
        ms.iter().map(|m| m.op.as_str()).collect()
    }

    fn scan_text(text: &str) -> Result<BTreeMap<usize, String>, PragmaError> {
        scan_pragmas(text, &Lang::Bash.analyze(text, &RULES).unwrap().comments)
    }

    fn skips(text: &str, opts: GenOptions) -> BTreeMap<usize, String> {
        mutants_with(text, opts)
            .into_iter()
            .filter_map(|m| m.skip.map(|s| (m.line, s)))
            .collect()
    }

    fn strs(pairs: &[(usize, &str)]) -> BTreeMap<usize, String> {
        pairs.iter().map(|&(n, s)| (n, s.to_string())).collect()
    }

    #[test]
    fn skips_comments_blank_eval_and_function_definitions() {
        assert!(mutants_of("# a && b\n\neval \"$(x)\"\nmain() {\n  :\n}\n").is_empty());
        assert!(mutants_of("").is_empty());
    }

    #[test]
    fn every_position_vs_first_only() {
        let text = "[[ -n $a ]] && [[ -n $b ]] && x\n";
        let all = mutants_of(text);
        assert_eq!(of_op(&all, "and_to_or").len(), 2);
        assert_eq!(of_op(&all, "test_n_to_z").len(), 2);
        let first = mutants_with(
            text,
            GenOptions {
                first_only: true,
                ..Default::default()
            },
        );
        assert_eq!(of_op(&first, "and_to_or").len(), 1);
        assert_eq!(of_op(&first, "test_n_to_z").len(), 1);
    }

    #[test]
    fn apply_replaces_only_the_target_line_and_keeps_trailing_newline() {
        let text = "a=1\n  x && y\nb=2\n";
        let ms = mutants_of(text);
        let m = of_op(&ms, "and_to_or")[0];
        assert_eq!(m.apply(text), "a=1\n  x || y\nb=2\n");
        assert_eq!((m.line, m.col), (2, 4)); // 演算子の前の空白から数える
    }

    #[test]
    fn delete_statement_targets() {
        let text =
            "query+=(\"a=$b\")\n[[ -n \"$x\" ]] && query+=(\"c\")\nreturn 3\necho hi\nret=$(f)\nargc_foo=1\nls\n";
        let deleted: Vec<usize> = mutants_of(text)
            .iter()
            .filter(|m| m.op == "delete_statement")
            .map(|m| m.line)
            .collect();
        assert_eq!(deleted, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn ids_are_unique_even_for_identical_lines_and_ignore_line_numbers() {
        let text = "f() {\n  return 1\n}\ng() {\n  return 1\n}\n";
        let ms = mutants_of(text);
        let ids: std::collections::HashSet<_> = ms.iter().map(|m| &m.id).collect();
        assert_eq!((ids.len(), ms.len()), (4, 4)); // 各 return 1 に 2 種類
        let shifted = mutants_of(&format!("# x\n{text}"));
        assert_eq!(
            ms.iter().map(|m| &m.id).collect::<Vec<_>>(),
            shifted.iter().map(|m| &m.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn ids_match_the_python_version() {
        // Python 版の mutant_id で作った値
        assert_eq!(mutant_id("x.sh", "and_to_or", "a && b", 0, 0), "53e9f70de4");
        assert_eq!(mutant_id("x.sh", "and_to_or", "a && b", 1, 2), "122cac70f0");
        assert_eq!(mutant_id("日本語.sh", "op", "日本語 && x", 0, 0), "c647686838");
    }

    #[test]
    fn ids_count_identical_lines_and_repeated_operators() {
        let ms = mutants_of("a && b\na && b\na && b\n");
        let ids: Vec<_> = of_op(&ms, "and_to_or").iter().map(|m| m.id.clone()).collect();
        assert_eq!(
            ids,
            (0..3)
                .map(|k| mutant_id("x.sh", "and_to_or", "a && b", 0, k))
                .collect::<Vec<_>>()
        );

        let ms = mutants_of("x && y && z\n");
        let ms = of_op(&ms, "and_to_or");
        let ids: Vec<_> = ms.iter().map(|m| m.id.clone()).collect();
        assert_eq!(
            ids,
            (0..2)
                .map(|k| mutant_id("x.sh", "and_to_or", "x && y && z", k, 0))
                .collect::<Vec<_>>()
        );
        assert_eq!(ms.iter().map(|m| m.col).collect::<Vec<_>>(), [2, 7]);
    }

    #[test]
    fn pragma_trailing_standalone_and_block() {
        let text = [
            "a && b  # mutate: skip 理由A", // 1: この行
            "# mutate: skip 理由B",         // 2: 次のコード行(空行・コメントを飛ばす)
            "",                             // 3
            "# 普通のコメント",             // 4
            "c && d",                       // 5: 2 の pragma が効く
            "e && f",                       // 6: 対象
            "# mutate: skip-start 理由C",   // 7
            "g && h",                       // 8: ブロック内
            "# mutate: skip-end",           // 9
            "i && j",                       // 10: 対象
        ]
        .join("\n");
        let want = strs(&[(1, "理由A"), (5, "理由B"), (8, "理由C")]);
        assert_eq!(scan_text(&text).unwrap(), want);
        assert_eq!(skips(&text, GenOptions::default()), want);
        assert!(
            skips(
                &text,
                GenOptions {
                    pragma: false,
                    ..Default::default()
                }
            )
            .is_empty()
        );
    }

    #[test]
    fn unbalanced_block_pragmas_raise() {
        for text in [
            "# mutate: skip-start\nx && y\n",
            "x && y\n# mutate: skip-end\n",
            "# mutate: skip-start\n# mutate: skip-start\n",
        ] {
            assert!(scan_text(text).is_err(), "{text}");
            assert!(
                generate(text, "x.sh", &RULES, Lang::Bash, &GenOptions::default()).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn pragma_error_messages_name_the_right_lines() {
        let msg = |t: &str| scan_text(t).unwrap_err().0;
        assert_eq!(
            msg("# mutate: skip-start 理由A\nx\n# mutate: skip-start 理由B\n"),
            "3 行目: skip-start が入れ子です(1 行目から開いたまま)"
        );
        assert_eq!(
            msg("x\n# mutate: skip-end\n"),
            "2 行目: skip-end に対応する skip-start がありません"
        );
        assert_eq!(
            msg("x\n# mutate: skip-start 理由\ny\n"),
            "2 行目: skip-start に対応する skip-end がありません"
        );
        assert!(
            scan_text("# mutate: skip-start\n# mutate: skip-end\n")
                .unwrap()
                .is_empty()
        ); // 閉じたあとは持ち越さない
    }

    #[test]
    fn pragma_error_is_reachable_through_anyhow_and_dump_json() {
        let text = "x\n# mutate: skip-end\n";
        let r = generate(text, "x.sh", &RULES, Lang::Bash, &GenOptions::default());
        assert_eq!(
            dump_json(text, Lang::Bash, r).unwrap(),
            json!({"error": "2 行目: skip-end に対応する skip-start がありません"})
        );
    }

    #[test]
    fn pragma_comment_is_not_part_of_the_mutant() {
        let text = "a && b  # mutate: skip x\n";
        let ms = mutants_of(text);
        let m = of_op(&ms, "and_to_or")[0];
        assert_eq!((m.original.as_str(), m.mutated.as_str()), ("a && b", "a || b"));
        assert_eq!(m.apply(text), "a || b  # mutate: skip x\n");
        assert_eq!(m.id, of_op(&mutants_of("a && b\n"), "and_to_or")[0].id); // pragma の付け外しで ID は変わらない
    }

    #[test]
    fn pragma_text_inside_strings_heredocs_and_jq_is_not_a_pragma() {
        for text in [
            "echo \"a && b # mutate: skip\"\n",        // 文字列の中
            "cat <<EOF\nx && y # mutate: skip\nEOF\n", // here-doc の中
            "jq -n '.a # mutate: skip-start\n'\n",     // jq のプログラムの中(jq のコメント)
        ] {
            assert!(scan_text(text).unwrap().is_empty(), "{text}");
            assert!(skips(text, GenOptions::default()).is_empty(), "{text}");
        }
    }

    #[test]
    fn trailing_pragma_on_an_indented_later_line_is_cut_at_the_right_place() {
        let text = "x\n  a && b  # mutate: skip 理由\n";
        let ms = mutants_of(text);
        let m = of_op(&ms, "and_to_or")[0];
        assert_eq!(
            (m.line, m.col, m.original.as_str(), m.mutated.as_str()),
            (2, 4, "a && b", "a || b")
        );
        assert_eq!(m.skip.as_deref(), Some("理由"));
        assert_eq!(m.apply(text), "x\n  a || b  # mutate: skip 理由\n");
    }

    #[test]
    fn without_pragma_the_comment_stays_part_of_the_line() {
        let ms = mutants_with(
            "a && b  # mutate: skip 理由\n",
            GenOptions {
                pragma: false,
                ..Default::default()
            },
        );
        let m = of_op(&ms, "and_to_or")[0];
        assert_eq!(
            (m.original.as_str(), m.skip.as_deref()),
            ("a && b  # mutate: skip 理由", None)
        );
    }

    #[test]
    fn statement_deletion_replaces_the_whole_line_including_trailing_spaces() {
        let text = "f() {\n  return 1   \n}\n";
        let ms = mutants_of(text);
        let applied = |op: &str| of_op(&ms, op)[0].apply(text);
        assert_eq!(applied("delete_statement"), "f() {\n:\n}\n");
        assert_eq!(applied("return1_to_return0"), "f() {\n  return 0   \n}\n");
    }

    #[test]
    fn positions_are_bytes_but_col_counts_characters() {
        let text = "日本語 && x\n";
        let ms = mutants_of(text);
        let m = of_op(&ms, "and_to_or")[0];
        assert_eq!((m.col, m.start), (4, "日本語".len())); // 文字では 4 番目、バイトでは 9
        assert_eq!(m.apply(text), "日本語 || x\n");
        assert_eq!(m.original, "日本語 && x");

        // 多バイト文字の直前から始まる重なった一致も、文字の途中で切れない
        let ms = mutants_of("あ -n -n い\n");
        assert_eq!(of_op(&ms, "test_n_to_z").len(), 2);
        assert_eq!(find_all("あ -n -n い", " -n "), [3, 6]);
        assert!(find_all("abc", "").is_empty());
        assert_eq!(find_all("aaa", "aa"), [0, 1]); // 重なりを許す
    }

    #[test]
    fn crlf_is_kept_as_it_is_and_the_cr_is_part_of_the_line_ending() {
        let text = "a && b\r\n  return 1   \r\nx && y  # mutate: skip 理由\r\n";
        let ms = mutants_of(text);
        let and = of_op(&ms, "and_to_or");
        assert_eq!(
            (and[0].original.as_str(), and[0].mutated.as_str()),
            ("a && b", "a || b")
        );
        assert_eq!(and[0].apply(text).lines().next(), Some("a || b"));
        assert!(and[0].apply(text).starts_with("a || b\r\n  return 1   \r\n")); // \r\n は変わらない
        // 文の削除は、行末の空白は消すが、\r\n は残す
        let del = of_op(&ms, "delete_statement")[0];
        assert_eq!(del.apply(text), "a && b\r\n:\r\nx && y  # mutate: skip 理由\r\n");
        // 行末の pragma コメントの取り除きも、\r に邪魔されない
        let last = and.last().unwrap();
        assert_eq!(
            (last.line, last.mutated.as_str(), last.skip.as_deref()),
            (3, "x || y", Some("理由"))
        );
    }

    /// LF の入力と、それを CRLF にした入力で、位置以外は同じ mutant になる(位置は、手前の `\r` の数だけずれる)。
    #[test]
    fn crlf_gives_the_same_mutants_as_lf_except_for_offsets() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/corpus");
        for (name, lang) in [
            ("tiny.sh", Lang::Bash),
            ("jqdemo.sh", Lang::Bash),
            ("mut.fish", Lang::Fish),
        ] {
            let lf = std::fs::read_to_string(dir.join(name)).unwrap();
            let crlf = lf.replace('\n', "\r\n");
            let rules = rules::load(None, lang).unwrap();
            let opts = GenOptions {
                strings: Strings::All,
                jq: JqMode::Ops,
                ..Default::default()
            };
            let a = generate(&lf, name, &rules, lang, &opts).unwrap();
            let b = generate(&crlf, name, &rules, lang, &opts).unwrap();
            assert_eq!(a.len(), b.len(), "{name}");
            assert!(!a.is_empty());
            let shift = |off: usize| lf[..off].matches('\n').count(); // 手前の改行の数 = 増えた `\r` の数
            for (x, y) in a.iter().zip(&b) {
                assert_eq!(
                    (&x.id, x.line, x.col, &x.op, &x.original, &x.mutated, &x.repl, &x.skip),
                    (&y.id, y.line, y.col, &y.op, &y.original, &y.mutated, &y.repl, &y.skip),
                    "{name}"
                );
                assert_eq!(
                    (x.start + shift(x.start), x.end + shift(x.end)),
                    (y.start, y.end),
                    "{name} {}",
                    x.id
                );
            }
        }
    }

    fn strings(text: &str, mode: Strings) -> Vec<(String, usize, String)> {
        mutants_with(
            text,
            GenOptions {
                strings: mode,
                ..Default::default()
            },
        )
        .into_iter()
        .filter(|m| m.op == "string_wrap" || m.op == "message_replace")
        .map(|m| (m.op, m.line, m.mutated))
        .collect()
    }

    const STRING_TEXT: &str = "URL=\"https://x\"\necho \"oops $v tail\" >&2\necho \"plain\"\nx=''\n";

    #[test]
    fn string_mutations_data_and_all() {
        let t = |op: &str, line: usize, s: &str| (op.to_string(), line, s.to_string());
        // 空の '' は対象外
        assert_eq!(
            strings(STRING_TEXT, Strings::Data),
            [
                t("string_wrap", 1, "URL=\"XXhttps://xXX\""),
                t("string_wrap", 3, "echo \"XXplainXX\"")
            ]
        );
        assert_eq!(
            strings(STRING_TEXT, Strings::All),
            [
                t("string_wrap", 1, "URL=\"XXhttps://xXX\""),
                t("message_replace", 2, "echo \"XX$v tail\" >&2"),
                t("message_replace", 2, "echo \"oops $v-XX\" >&2"), // `$v` の直後は -XX(変数名が伸びないように)
                t("string_wrap", 3, "echo \"XXplainXX\""),
            ]
        );
        assert!(strings(STRING_TEXT, Strings::None).is_empty());

        // 位置と置換の中身(apply すると、その1か所だけが変わる)
        let ms = mutants_with(
            STRING_TEXT,
            GenOptions {
                strings: Strings::Data,
                ..Default::default()
            },
        );
        let m = ms.iter().find(|m| m.line == 3 && m.op == "string_wrap").unwrap();
        assert_eq!((m.col, &m.jq), (7, &None));
        assert_eq!(m.apply(STRING_TEXT), STRING_TEXT.replace("\"plain\"", "\"XXplainXX\""));
    }

    #[test]
    fn double_quoted_strings_are_split_per_line_but_a_raw_string_is_one_fragment() {
        // tree-sitter は "..." の中身を行ごとに分ける(Python 版と同じ)
        let text = "x=\"a\nb\"\n";
        let ms = mutants_with(
            text,
            GenOptions {
                strings: Strings::Data,
                ..Default::default()
            },
        );
        assert_eq!(
            ms.iter().map(|m| (m.line, m.mutated.as_str())).collect::<Vec<_>>(),
            [(1, "x=\"XXaXX"), (2, "XXbXX\"")]
        );

        // '...' は1つの断片。複数行にまたがると、表示は最初の行だけ、apply は全体
        let text = "x='a\nb'\n";
        let ms = mutants_with(
            text,
            GenOptions {
                strings: Strings::Data,
                ..Default::default()
            },
        );
        assert_eq!(ms.len(), 1);
        assert_eq!((ms[0].line, ms[0].mutated.as_str()), (1, "x='XXa"));
        assert_eq!(ms[0].apply(text), "x='XXa\nbXX'\n");
    }

    const JQ_TEXT: &str = "jq -r --argjson v 1 '.[0] + 10 | \"7\" + 2'\n";

    fn jq_ops(text: &str) -> Vec<Mutant> {
        mutants_with(
            text,
            GenOptions {
                jq: JqMode::Ops,
                ..Default::default()
            },
        )
    }

    /// 変異後のプログラム部分だけを取り出す。
    fn jq_program_after(text: &str, m: &Mutant) -> String {
        let p = m.jq.as_ref().unwrap();
        let end = p.end + m.repl.len() - (m.end - m.start);
        m.apply(text)[p.start..end].to_string()
    }

    #[test]
    fn jq_mutations_exact_list_in_position_order() {
        let ms = jq_ops(JQ_TEXT);
        assert_eq!(
            op_names(&ms),
            [
                "jq_int_plus1",
                "jq_add_to_sub",
                "jq_int_plus1",
                "jq_int_minus1",
                "jq_string_wrap",
                "jq_add_to_sub",
                "jq_int_plus1",
                "jq_int_minus1"
            ]
        );
        let progs: Vec<String> = ms.iter().map(|m| jq_program_after(JQ_TEXT, m)).collect();
        assert_eq!(
            progs,
            [
                ".[1] + 10 | \"7\" + 2", // 先頭の 0 は +1 だけ(-1 は負になるので作らない)
                ".[0] - 10 | \"7\" + 2",
                ".[0] + 11 | \"7\" + 2",
                ".[0] + 9 | \"7\" + 2",
                ".[0] + 10 | \"XX7XX\" + 2", // 文字列の中の 7 は数としては触らない。その後ろの 2 も作る
                ".[0] + 10 | \"7\" - 2",
                ".[0] + 10 | \"7\" + 3",
                ".[0] + 10 | \"7\" + 1",
            ]
        );
        let prog = JqProgram {
            start: JQ_TEXT.find(".[0]").unwrap(),
            end: JQ_TEXT.find("'\n").unwrap(),
            variables: vec!["v".to_string()],
        };
        assert!(ms.iter().all(|m| m.jq.as_ref() == Some(&prog) && m.skip.is_none()));
        let ids: std::collections::HashSet<_> = ms.iter().map(|m| &m.id).collect();
        assert_eq!(ids.len(), ms.len());
        assert!(ms.windows(2).all(|w| w[0].col <= w[1].col));
    }

    #[test]
    fn jq_empty_string_literal_and_bash_operators_do_not_apply() {
        assert!(jq_ops("jq -r '\"\" | .a'\n").is_empty());
        // jq の中の ` > ` に bash 用の演算子は当てない。外側(bash)の ` && ` には当てる
        assert_eq!(op_names(&mutants_of("jq -r '.a > 1' && x\n")), ["and_to_or"]);
    }

    #[test]
    fn jq_int_one_can_become_zero_and_huge_ints_are_left_alone() {
        let text = "jq -r '.[1]'\n";
        let ms = jq_ops(text);
        assert_eq!(op_names(&ms), ["jq_int_plus1", "jq_int_minus1"]);
        let progs: Vec<String> = ms.iter().map(|m| jq_program_after(text, m)).collect();
        assert_eq!(progs, [".[2]", ".[0]"]);
        // i64 に収まらない数は対象にしない(落ちない)
        assert!(jq_ops("jq -r '.[99999999999999999999]'\n").is_empty());
    }

    #[test]
    fn multi_line_jq_programs_get_mutants_on_the_line_where_they_are() {
        let text = "jq -r '\n  .a >= 1\n  | .b\n'\n";
        let ms = jq_ops(text);
        let ge = of_op(&ms, "jq_ge_to_gt")[0];
        assert_eq!((ge.line, ge.mutated.as_str()), (2, ".a > 1"));
        assert_eq!(ge.apply(text), "jq -r '\n  .a > 1\n  | .b\n'\n");
    }

    #[test]
    fn combos_have_the_names_used_by_the_python_tool() {
        let names: Vec<_> = combos().into_iter().map(|(n, _)| n).collect();
        assert_eq!(
            names,
            [
                "default",
                "first_only",
                "no_pragma",
                "strings_data",
                "strings_all",
                "jq_ops",
                "strings_all+jq_ops"
            ]
        );
    }

    #[test]
    fn dump_json_has_char_offsets_and_the_jq_program() {
        let text = "echo \"世界\" && jq '.a + 1'\n";
        let ms = mutants_with(
            text,
            GenOptions {
                jq: JqMode::Ops,
                strings: Strings::Data,
                ..Default::default()
            },
        );
        let v = dump_json(text, Lang::Bash, Ok(ms)).unwrap();
        let m = v["mutants"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["op"] == "and_to_or")
            .unwrap();
        assert_eq!((m["start"].as_u64(), m["end"].as_u64()), (Some(9), Some(13))); // 文字単位
        let j = v["mutants"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["op"] == "jq_add_to_sub")
            .unwrap();
        assert_eq!(j["jq"], json!({"start": 17, "end": 23, "variables": []}));
        assert_eq!(m["jq"], Value::Null);
    }
}
