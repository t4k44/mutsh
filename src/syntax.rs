//! tree-sitter での構文解析。コメント、文字列のリテラル部分、jq のプログラムの位置を取り出す。
//!
//! 位置は**バイト単位**(tree-sitter と `&str` のスライスに合わせる)。Python 版は文字単位だった。
//! 結果 JSON の `col` や、Python 版との照合のように文字単位が要るところでだけ [`byte_to_char`] で直す。

use std::collections::HashSet;

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use tree_sitter::{Language, Node, Parser, Tree};

use crate::rules::Rules;

/// jq のプログラム本体(引用符の内側)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JqProgram {
    pub start: usize,
    pub end: usize,
    /// `--arg` / `--argjson` などで渡している変数名(構文チェックでダミー値を渡す)。
    pub variables: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// URL・キー・書式など、外部コマンドに渡す文字列。
    Data,
    /// 人に見せるメッセージ(stderr に出す echo / printf)。
    Message,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Data => "data",
            Kind::Message => "message",
        }
    }
}

/// 文字列のリテラル部分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fragment {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
    /// 直前が `$name`(変異で名前が伸びないよう、先頭を非識別子文字にする)。
    pub after_var: bool,
}

/// `#` から行末まで。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comment {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Analysis {
    pub jq_programs: Vec<JqProgram>,
    pub fragments: Vec<Fragment>,
    pub comments: Vec<Comment>,
}

impl Analysis {
    pub fn in_jq(&self, pos: usize) -> bool {
        self.jq_programs.iter().any(|p| p.start <= pos && pos < p.end)
    }
}

fn parse(language: &Language, text: &str) -> Result<Tree> {
    let mut parser = Parser::new();
    parser.set_language(language).context("文法を読み込めません")?;
    parser
        .parse(text, None)
        .ok_or_else(|| anyhow!("構文解析に失敗しました"))
}

/// 先行順(ドキュメント順)に全ノードを返す。
fn walk(root: Node) -> Vec<Node> {
    let mut out = Vec::new();
    let mut cursor = root.walk();
    'tree: loop {
        out.push(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'tree;
            }
        }
    }
    out
}

fn children(n: Node) -> Vec<Node> {
    let mut cursor = n.walk();
    n.children(&mut cursor).collect()
}

fn comments(nodes: &[Node]) -> Vec<Comment> {
    nodes
        .iter()
        .filter(|n| n.kind() == "comment")
        .map(|n| Comment {
            start: n.start_byte(),
            end: n.end_byte(),
        })
        .collect()
}

/// Python 版の `re.match`(先頭から一致)に合わせる。ルールの正規表現は `^` 付きなので、通常は `is_match` と同じ。
fn matches_at_start(re: &regex::Regex, s: &str) -> bool {
    re.find(s).is_some_and(|m| m.start() == 0)
}

/// jq コマンドの引数から、プログラムの raw_string と、渡している変数名を探す。
fn find_jq_program<'t>(cmd: Node<'t>, text: &str, rules: &Rules) -> (Option<Node<'t>>, Vec<String>) {
    let txt = |n: Node| text.get(n.start_byte()..n.end_byte()).unwrap_or_default();
    let args: Vec<Node> = children(cmd)
        .into_iter()
        .filter(|c| c.kind() != "command_name" && !c.kind().ends_with("redirect"))
        .collect();
    let mut variables = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i];
        let t = txt(a);
        if a.kind() == "word" && rules.jq.name_value_opts.contains(t) {
            variables.extend(args.get(i + 1).map(|x| txt(*x).to_string())); // 値が足りなくても落ちない
            i += 3;
        } else if a.kind() == "word" && rules.jq.value_opts.contains(t) {
            i += 2;
        } else if a.kind() == "word" && t.starts_with('-') {
            i += 1;
        } else {
            return ((a.kind() == "raw_string").then_some(a), variables);
        }
    }
    (None, variables)
}

/// 文字列が「人に見せるメッセージ」か「データ」か。stderr に出す echo / printf の引数だけがメッセージ。
fn kind_of(n: Node, text: &str, rules: &Rules) -> Kind {
    let txt = |n: Node| text.get(n.start_byte()..n.end_byte()).unwrap_or_default();
    let mut p = n.parent();
    while let Some(x) = p {
        if x.kind() == "command" {
            break;
        }
        p = x.parent();
    }
    if let Some(cmd) = p
        && let (Some(name), Some(outer)) = (cmd.child_by_field_name("name"), cmd.parent())
        && rules.strings.message_commands.contains(txt(name))
    {
        // リダイレクトは command ではなく、それを包む redirected_statement の子
        let to_stderr = children(outer)
            .into_iter()
            .filter(|c| c.kind() == "file_redirect")
            .any(|c| matches_at_start(&rules.strings.message_redirect, &txt(c).replace(' ', "")));
        if to_stderr {
            return Kind::Message;
        }
    }
    Kind::Data
}

/// bash の解析。`rules` からは jq コマンド・jq のオプション・メッセージのコマンドとリダイレクトを使う。
pub fn analyze(text: &str, rules: &Rules) -> Result<Analysis> {
    let tree = parse(&tree_sitter_bash::LANGUAGE.into(), text)?;
    let nodes = walk(tree.root_node());
    let txt = |n: Node| text.get(n.start_byte()..n.end_byte()).unwrap_or_default();

    let mut programs = Vec::new();
    let mut program_keys = HashSet::new();
    for n in nodes.iter().filter(|n| n.kind() == "command") {
        let Some(name) = n.child_by_field_name("name") else {
            continue;
        };
        if !rules.jq.commands.iter().any(|c| c == txt(name)) {
            continue;
        }
        let (prog, variables) = find_jq_program(*n, text, rules);
        if let Some(p) = prog {
            let (start, end) = (p.start_byte() + 1, p.end_byte().saturating_sub(1));
            if end >= start {
                programs.push(JqProgram { start, end, variables });
                program_keys.insert((p.start_byte(), p.end_byte()));
            }
        }
    }

    let mut fragments = Vec::new();
    for n in &nodes {
        match n.kind() {
            "string" => {
                let kind = kind_of(*n, text, rules);
                let kids = children(*n);
                for (idx, c) in kids.iter().enumerate().filter(|(_, c)| c.kind() == "string_content") {
                    // string の先頭は常に `"` なので、idx は 1 以上
                    let after_var = idx.checked_sub(1).is_some_and(|i| kids[i].kind() == "simple_expansion");
                    fragments.push(Fragment {
                        start: c.start_byte(),
                        end: c.end_byte(),
                        kind,
                        after_var,
                    });
                }
            }
            "raw_string" if !program_keys.contains(&(n.start_byte(), n.end_byte())) => {
                let (start, end) = (n.start_byte() + 1, n.end_byte().saturating_sub(1));
                if end > start {
                    fragments.push(Fragment {
                        start,
                        end,
                        kind: kind_of(*n, text, rules),
                        after_var: false,
                    });
                }
            }
            _ => {}
        }
    }
    fragments.sort_by_key(|f| f.start);

    Ok(Analysis {
        jq_programs: programs,
        fragments,
        comments: comments(&nodes),
    })
}

/// fish 用。`# mutate: skip` の判定に使う comment だけ返す(文字列・jq の変異は fish では未対応)。
pub fn analyze_fish(text: &str) -> Result<Analysis> {
    let tree = parse(&tree_sitter_fish::language(), text)?;
    Ok(Analysis {
        comments: comments(&walk(tree.root_node())),
        ..Analysis::default()
    })
}

/// jq プログラムの文字列リテラルとコメントを見つける。
///
/// `mask[i]` が true のバイトは「コードではない」(文字列のリテラル部分・コメント)ので、演算子の変異を当てない。
/// 文字列の補間 `\\( ... )` の中はコードとして扱う。もう1つの戻り値は、文字列リテラルの断片 (開始, 終了)。
/// 区切りはすべて ASCII なので、バイト単位で読んで UTF-8 の途中に当たることはない。
pub fn jq_scan(prog: &str) -> (Vec<bool>, Vec<(usize, usize)>) {
    let b = prog.as_bytes();
    let n = b.len();
    let mut mask = vec![false; n];
    let mut frags = Vec::new();
    let mut in_str = vec![false]; // 括弧の外側から順に、文字列リテラルの中か。補間 \( の中は false(コード)
    let mut parens: Vec<usize> = Vec::new(); // 補間ごとの、開き括弧の深さ
    let mut frag_start = 0;
    let mut i = 0;
    while i < n {
        let c = b[i];
        if in_str.last().copied().unwrap_or(false) {
            mask[i] = true;
            if c == b'\\' {
                if i + 1 < n {
                    mask[i + 1] = true;
                    if b[i + 1] == b'(' {
                        frags.push((frag_start, i));
                        in_str.push(false);
                        parens.push(1);
                    }
                }
                i += 2;
                continue;
            }
            if c == b'"' {
                frags.push((frag_start, i));
                in_str.pop();
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => {
                in_str.push(true);
                mask[i] = true;
                frag_start = i + 1;
            }
            b'#' => {
                while i < n && b[i] != b'\n' {
                    mask[i] = true;
                    i += 1;
                }
                continue;
            }
            b'(' if !parens.is_empty() => *parens.last_mut().unwrap() += 1,
            b')' if !parens.is_empty() => {
                let depth = parens.last_mut().unwrap();
                *depth -= 1;
                if *depth == 0 {
                    parens.pop();
                    in_str.pop();
                    frag_start = i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    (mask, frags)
}

/// バイト位置 → 文字位置。終端の位置も含む(要素数は バイト数 + 1)。文字の途中のバイトは、その文字の位置。
pub fn byte_to_char(text: &str) -> Vec<usize> {
    let mut out = Vec::with_capacity(text.len() + 1);
    for (ci, ch) in text.chars().enumerate() {
        out.extend(std::iter::repeat_n(ci, ch.len_utf8()));
    }
    out.push(text.chars().count());
    out
}

/// Python 版の `tools/dump_analysis.py` と同じ形の JSON。位置は文字単位。照合用。
pub fn dump_json(text: &str, lang_name: &str, a: &Analysis) -> Value {
    let b2c = byte_to_char(text);
    let span = |s: usize, e: usize| (b2c[s], b2c[e]);
    json!({
        "lang": lang_name,
        "jq_programs": a.jq_programs.iter().map(|p| {
            let (start, end) = span(p.start, p.end);
            json!({"start": start, "end": end, "variables": p.variables})
        }).collect::<Vec<_>>(),
        "fragments": a.fragments.iter().map(|f| {
            let (start, end) = span(f.start, f.end);
            json!({"start": start, "end": end, "kind": f.kind.as_str(), "after_var": f.after_var})
        }).collect::<Vec<_>>(),
        "comments": a.comments.iter().map(|c| {
            let (start, end) = span(c.start, c.end);
            json!({"start": start, "end": end})
        }).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::rules;

    fn bash(text: &str) -> Analysis {
        analyze(text, &rules::load(None, Lang::Bash).unwrap()).unwrap()
    }

    /// (種類, after_var, 中身)
    fn frags(text: &str) -> Vec<(Kind, bool, &str)> {
        bash(text)
            .fragments
            .iter()
            .map(|f| (f.kind, f.after_var, &text[f.start..f.end]))
            .collect()
    }

    fn comment_texts<'a>(text: &'a str, a: &Analysis) -> Vec<&'a str> {
        a.comments.iter().map(|c| &text[c.start..c.end]).collect()
    }

    #[test]
    fn a_string_is_split_around_expansions_and_after_var_is_set() {
        assert_eq!(
            frags(r#"x="a $v b""#),
            [(Kind::Data, false, "a "), (Kind::Data, true, " b")]
        );
        // 展開の直前が変数のときだけ after_var(`${v}` は simple_expansion ではない)
        assert_eq!(frags(r#"x="${v}b""#), [(Kind::Data, false, "b")]);
        assert_eq!(frags(r#"x="$a$b""#), []); // リテラル部分が無い
    }

    #[test]
    fn echo_to_stderr_is_a_message_and_everything_else_is_data() {
        for redirect in [">&2", "1>&2", ">/dev/stderr", "> /dev/stderr"] {
            let t = format!(r#"echo "x" {redirect}"#);
            assert_eq!(frags(&t), [(Kind::Message, false, "x")], "{t}");
        }
        assert_eq!(frags(r#"printf "x" >&2"#), [(Kind::Message, false, "x")]);
        assert_eq!(frags(r#"echo "x" 1> &2"#), [(Kind::Data, false, "x")]); // `1> &2` は stderr への redirect ではない
        assert_eq!(frags(r#"echo "x""#), [(Kind::Data, false, "x")]); // stdout
        assert_eq!(frags(r#"echo "x" 2>&1"#), [(Kind::Data, false, "x")]); // stderr 向きではない
        assert_eq!(frags(r#"cat "x" >&2"#), [(Kind::Data, false, "x")]); // message_commands にない
        // 一番近い command(内側の echo)の外側だけを見る。外側の `>&2` は、内側の文字列には効かない(Python 版と同じ)
        assert_eq!(frags(r#"echo "$(echo "y")" >&2"#)[0].0, Kind::Data);
    }

    #[test]
    fn raw_strings_are_fragments_unless_empty() {
        assert_eq!(frags("echo ''"), []);
        assert_eq!(frags("echo 'a'"), [(Kind::Data, false, "a")]);
        assert_eq!(frags(r#"echo 'it'"'"'s'"#).len(), 3); // 'it' と "'" と 's'
    }

    #[test]
    fn jq_program_is_found_after_options_and_not_reported_as_a_fragment() {
        let t = "jq -r --arg a 1 --argjson b 2 '.x' f.json";
        let a = bash(t);
        assert_eq!(a.jq_programs.len(), 1);
        let p = &a.jq_programs[0];
        assert_eq!(&t[p.start..p.end], ".x");
        assert_eq!(p.variables, ["a", "b"]);
        assert!(a.fragments.is_empty(), "{:?}", a.fragments);

        let t = "jq --indent 2 -L lib '.a' f.json"; // 値を取るオプションを読み飛ばす
        assert_eq!(bash(t).jq_programs.len(), 1);
    }

    #[test]
    fn jq_without_a_raw_string_program_has_none() {
        assert!(bash("jq -f prog.jq data.json").jq_programs.is_empty()); // -f の値は prog.jq、次は word
        assert!(bash("jq . data.json").jq_programs.is_empty());
        assert!(bash(r#"jq ".a" x"#).jq_programs.is_empty()); // 二重引用符は対象外
        assert_eq!(frags(r#"jq ".a" x"#), [(Kind::Data, false, ".a")]);
        assert!(bash("jq").jq_programs.is_empty());
        assert!(bash("jq --arg only").jq_programs.is_empty()); // 値が足りなくても落ちない
        assert!(bash("jq -r").jq_programs.is_empty());
        assert!(bash("jqx '.a'").jq_programs.is_empty()); // コマンド名が jq ではない
    }

    #[test]
    fn in_jq_is_start_inclusive_and_end_exclusive() {
        let t = "jq '.ab' f";
        let a = bash(t);
        let p = &a.jq_programs[0];
        assert!(!a.in_jq(p.start - 1) && a.in_jq(p.start) && a.in_jq(p.end - 1) && !a.in_jq(p.end));
    }

    #[test]
    fn comments_are_nodes_not_text_matches() {
        let t = "echo \"# not\" # real\n# second\n";
        assert_eq!(comment_texts(t, &bash(t)), ["# real", "# second"]);
    }

    #[test]
    fn positions_are_bytes_and_byte_to_char_maps_them_back() {
        let t = "echo \"世界\" # 日本語";
        let a = bash(t);
        let f = a.fragments[0];
        assert_eq!(&t[f.start..f.end], "世界");
        assert_eq!(f.end - f.start, 6); // バイト
        let b2c = byte_to_char(t);
        assert_eq!(b2c[f.end] - b2c[f.start], 2); // 文字
        assert_eq!(b2c.len(), t.len() + 1);
        assert_eq!(byte_to_char("a世b"), [0, 1, 1, 1, 2, 3]);
        assert_eq!(byte_to_char(""), [0]);
    }

    #[test]
    fn fish_gives_comments_only() {
        let t = "echo \"a#b\" # c\n# mutate: skip\necho '#x'\n";
        let a = analyze_fish(t).unwrap();
        assert_eq!(comment_texts(t, &a), ["# c", "# mutate: skip"]);
        assert!(a.fragments.is_empty() && a.jq_programs.is_empty());
    }

    #[test]
    fn broken_or_empty_input_does_not_panic() {
        for t in [
            "",
            "\n",
            "echo \"unterminated",
            "jq '",
            "jq -r '.a | select(. >= 2\necho x",
            "'''",
            "\"$(",
        ] {
            let _ = bash(t);
            let _ = analyze_fish(t).unwrap();
        }
    }

    #[test]
    fn dump_json_uses_char_offsets() {
        let t = "echo \"世界\"\n";
        let v = dump_json(t, "bash", &bash(t));
        assert_eq!(v["lang"], "bash");
        assert_eq!(
            v["fragments"][0],
            json!({"start": 6, "end": 8, "kind": "data", "after_var": false})
        );
    }

    /// M = コードではない(文字列のリテラル・コメント)、. = コード
    fn mask_of(prog: &str) -> String {
        jq_scan(prog).0.iter().map(|&m| if m { 'M' } else { '.' }).collect()
    }

    #[test]
    fn jq_scan_mask() {
        let cases: &[(&str, String)] = &[
            (r#""ab" + 1"#, "MMMM....".into()),     // 先頭が文字列
            (r#""a\"b" + 1"#, "MMMMMM....".into()), // エスケープした引用符では閉じない
            (r#""\(1)""#, "MMM..M".into()),         // 補間の中はコード
            (r#""x\(1)y""#, "MMMM..MM".into()),
            (r#""x\(1 + (2))y""#, format!("MMMM{}MM", ".".repeat(8))), // 補間の中の括弧は深さを数える
            (r#""a\("b\(1)c")d""#, "MMMMMMMM..MM.MM".into()),          // 補間の中の文字列の中の補間
            ("1 # c\n2", "..MMM..".into()),                            // コメントは行末まで(改行は含まない)
            ("1 # c\n\"x\"", "..MMM.MMM".into()),                      // コメントのあとも読み続ける
            ("\"ab\\", "MMMM".into()),                                 // 末尾がバックスラッシュ(範囲外を読まない)
            ("\"\\(", "MMM".into()),                                   // 末尾が補間の開始
            // 補間の外の括弧は、深さを数えない(数えると、空のスタックに unwrap して落ちる)
            ("(1)", "...".into()),
            ("map(.a)", ".......".into()),
            (")", ".".into()),
        ];
        for (prog, want) in cases {
            assert_eq!(&mask_of(prog), want, "{prog}");
        }
    }

    #[test]
    fn jq_scan_fragments_are_the_literal_parts_of_strings() {
        let frag_texts =
            |prog: &str| -> Vec<String> { jq_scan(prog).1.iter().map(|&(s, e)| prog[s..e].to_string()).collect() };
        assert_eq!(
            frag_texts(r#".a | "x\(.b + 1)y" | . // "z" # 7 and 8"#),
            ["x", "y", "z"]
        );
        assert_eq!(frag_texts(r#""a\("b\(1)c")d""#), ["a", "b", "c", "d"]);
        assert_eq!(frag_texts(r#""""#), [""]); // 空の文字列は空の断片(呼び出し側で捨てる)
    }

    #[test]
    fn jq_scan_works_on_utf8_text_by_bytes() {
        let prog = r#""日本\(.a)語" + 1"#; // 多バイト文字の中で区切りを読み違えない
        let (mask, frags) = jq_scan(prog);
        assert_eq!(mask.len(), prog.len());
        let texts: Vec<&str> = frags.iter().map(|&(s, e)| &prog[s..e]).collect();
        assert_eq!(texts, ["日本", "語"]);
        assert!(!mask[prog.find('+').unwrap()]);
        // バックスラッシュの直後が多バイト文字でも、文字列の中なら全部コード扱いにならない
        let (mask, _) = jq_scan(r#""\あ" + 1"#);
        assert!(mask[..mask.len() - 4].iter().all(|&m| m) && mask[mask.len() - 3..].iter().all(|&m| !m));
    }

    #[test]
    fn an_empty_jq_program_is_kept_with_an_empty_range() {
        // `jq '' f`: 引用符だけのプログラム。範囲は空だが、捨てない
        let a = bash("jq '' f\n");
        assert_eq!(a.jq_programs.len(), 1);
        let p = &a.jq_programs[0];
        assert_eq!((p.start, p.end), (4, 4)); // `jq ` の次の `'` が 3、その中身は 4..4
    }
}
