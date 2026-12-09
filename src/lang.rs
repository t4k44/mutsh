//! 言語(bash / fish)の選択。--lang の指定 > 拡張子 > シバン(#!)> bash の順で決める。
//! 構文チェックのコマンドと、解析(tree-sitter)の選び分けもここに置く。

use std::path::Path;

use anyhow::Result;
use clap::ValueEnum;

use crate::rules::Rules;
use crate::syntax::{self, Analysis};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LangChoice {
    /// 拡張子(.fish は fish、.sh / .bash は bash)で決める。拡張子で決まらなければ、1 行目のシバンで決める(どれでもなければ bash)
    Auto,
    Bash,
    Fish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Bash,
    Fish,
}

/// 言語を何から決めたか(判定の根拠)。誤判定に気づけるよう、エラーの表示に使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// `--lang` の指定
    Option,
    /// 拡張子(.fish / .sh / .bash)
    Extension,
    /// 1 行目のシバン(`#!`)
    Shebang,
    /// どれでもない(bash)
    Default,
}

impl Basis {
    pub fn describe(self) -> &'static str {
        match self {
            Basis::Option => "--lang の指定",
            Basis::Extension => "拡張子",
            Basis::Shebang => "シバン",
            Basis::Default => "既定(bash)",
        }
    }
}

/// 言語の判定結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub lang: Lang,
    pub basis: Basis,
    /// 利用者に伝えたいこと(対応していないインタプリタなど)。判定は止めず、警告として出す
    pub warning: Option<String>,
}

impl LangChoice {
    /// 言語を決める。`first_line` は対象の 1 行目(シバンを見るため。空なら、シバンは見ない)。
    ///
    /// 順序: `--lang` の指定 > 拡張子(`.fish` / `.sh` / `.bash`)> シバン > bash。
    /// シバンを見るのは、拡張子で決まらないファイル(`PATH` に置く実行ファイルなど)だけ。
    pub fn detect(self, target: &Path, first_line: &str) -> Picked {
        let by = |lang, basis| Picked {
            lang,
            basis,
            warning: None,
        };
        match self {
            LangChoice::Bash => return by(Lang::Bash, Basis::Option),
            LangChoice::Fish => return by(Lang::Fish, Basis::Option),
            LangChoice::Auto => {}
        }
        match target.extension().and_then(|e| e.to_str()) {
            Some("fish") => return by(Lang::Fish, Basis::Extension),
            Some("sh" | "bash") => return by(Lang::Bash, Basis::Extension),
            _ => {}
        }
        let Some(name) = shebang_interpreter(first_line) else {
            return by(Lang::Bash, Basis::Default);
        };
        match interpreter_lang(name) {
            Some(lang) => by(lang, Basis::Shebang),
            None => Picked {
                warning: Some(format!(
                    "シバンのインタプリタ「{name}」には対応していません。bash として扱います(--lang で指定できます)"
                )),
                ..by(Lang::Bash, Basis::Default)
            },
        }
    }

    /// シバンを見ない判定(テキストを持たない呼び出し用)。対象を読める場合は、`detect` を使う。
    pub fn pick(self, target: &Path) -> Lang {
        self.detect(target, "").lang
    }
}

/// 1 行目(`#!...`)から、インタプリタの名前(パスの末尾)を取り出す。
/// `env` は読み飛ばし、そのオプション(`-S`、`-i`、`-u NAME` など)と `NAME=値` も飛ばして、
/// 実際のコマンド名を返す。シバンでなければ(または、コマンドが無ければ)None。
pub fn shebang_interpreter(first_line: &str) -> Option<&str> {
    let rest = first_line.trim_end().strip_prefix("#!")?;
    let mut tokens = rest.split_whitespace();
    let prog = basename(tokens.next()?);
    if prog != "env" {
        return Some(prog);
    }
    while let Some(t) = tokens.next() {
        if matches!(t, "-u" | "-C" | "-P" | "-a" | "--unset" | "--chdir" | "--argv0") {
            tokens.next(); // 値を取るオプション。値も飛ばす
        } else if !t.starts_with('-') && !t.contains('=') {
            return Some(basename(t));
        }
    }
    None
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// インタプリタ名から言語を決める。対応していなければ None。
fn interpreter_lang(name: &str) -> Option<Lang> {
    match name {
        "fish" => Some(Lang::Fish),
        "bash" | "sh" => Some(Lang::Bash),
        _ => None,
    }
}

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Lang::Bash => "bash",
            Lang::Fish => "fish",
        }
    }

    /// 構文チェックのコマンド。終了コードが 0 以外なら、その mutant は unviable(テストを回さない)。
    pub fn syntax_cmd(self, path: &str) -> Vec<String> {
        let cmd: [&str; 3] = match self {
            Lang::Bash => ["bash", "-n", path],
            Lang::Fish => ["fish", "--no-execute", path],
        };
        cmd.map(String::from).into()
    }

    /// コメント・文字列・jq の位置を取り出す。fish は comment だけ(Python 版と同じ)。
    pub fn analyze(self, text: &str, rules: &Rules) -> Result<Analysis> {
        match self {
            Lang::Bash => syntax::analyze(text, rules),
            Lang::Fish => syntax::analyze_fish(text),
        }
    }

    /// バイナリに埋め込んだ既定のルール(Python 版の rules.json / rules-fish.json と同じ形式)。
    pub fn default_rules(self) -> &'static str {
        match self {
            Lang::Bash => include_str!("../rules/rules.json"),
            Lang::Fish => include_str!("../rules/rules-fish.json"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_the_extension_of_the_target() {
        assert_eq!(LangChoice::Auto.pick(Path::new("a/b.fish")), Lang::Fish);
        assert_eq!(LangChoice::Auto.pick(Path::new("a/b.sh")), Lang::Bash);
        assert_eq!(LangChoice::Auto.pick(Path::new("fish")), Lang::Bash); // 拡張子ではない
        assert_eq!(LangChoice::Auto.pick(Path::new("b.fish.sh")), Lang::Bash);
    }

    #[test]
    fn syntax_commands() {
        assert_eq!(Lang::Bash.syntax_cmd("x.sh"), ["bash", "-n", "x.sh"]);
        assert_eq!(Lang::Fish.syntax_cmd("x.fish"), ["fish", "--no-execute", "x.fish"]);
    }

    #[test]
    fn explicit_choice_wins_over_the_extension() {
        assert_eq!(LangChoice::Bash.pick(Path::new("b.fish")), Lang::Bash);
        assert_eq!(LangChoice::Fish.pick(Path::new("b.sh")), Lang::Fish);
    }

    // ---- シバン

    #[test]
    fn shebang_interpreter_reads_the_command_name() {
        let cases: [(&str, Option<&str>); 17] = [
            ("#!/usr/bin/fish", Some("fish")),
            ("#!/bin/bash", Some("bash")),
            ("#!/bin/sh", Some("sh")),
            ("#!fish", Some("fish")),                      // パスなし
            ("#! /usr/bin/fish", Some("fish")),            // #! のあとの空白
            ("#!/usr/bin/fish --no-config", Some("fish")), // オプション付き
            ("#!/usr/bin/fish\r", Some("fish")),           // CRLF
            ("#!/usr/bin/env fish", Some("fish")),
            ("#!/usr/bin/env -S fish --no-config", Some("fish")),
            ("#!/usr/bin/env -i FOO=1 bash", Some("bash")), // フラグと NAME=値を飛ばす
            ("#!/usr/bin/env -u HOME fish", Some("fish")),  // 値を取るオプション
            ("#!/usr/bin/env --chdir /tmp bash", Some("bash")),
            ("#!/usr/bin/env python3", Some("python3")),
            ("#!/usr/bin/env", None), // コマンドが無い
            ("#!", None),
            ("echo hi", None), // シバンではない
            ("", None),
        ];
        for (line, want) in cases {
            assert_eq!(shebang_interpreter(line), want, "{line:?}");
        }
    }

    fn detect(choice: LangChoice, target: &str, first_line: &str) -> Picked {
        choice.detect(Path::new(target), first_line)
    }

    #[test]
    fn shebang_decides_when_the_extension_does_not() {
        for target in ["jj-release", "bin/tool", "tool.rc", ".hidden"] {
            let p = detect(LangChoice::Auto, target, "#!/usr/bin/env fish");
            assert_eq!(
                (p.lang, p.basis, p.warning),
                (Lang::Fish, Basis::Shebang, None),
                "{target}"
            );
            let p = detect(LangChoice::Auto, target, "#!/bin/bash");
            assert_eq!((p.lang, p.basis), (Lang::Bash, Basis::Shebang), "{target}");
        }
        assert_eq!(detect(LangChoice::Auto, "x", "#!/bin/sh").lang, Lang::Bash);
    }

    #[test]
    fn extension_wins_over_the_shebang() {
        let p = detect(LangChoice::Auto, "a.sh", "#!/usr/bin/env fish");
        assert_eq!((p.lang, p.basis), (Lang::Bash, Basis::Extension));
        let p = detect(LangChoice::Auto, "a.bash", "#!/usr/bin/env fish");
        assert_eq!((p.lang, p.basis), (Lang::Bash, Basis::Extension));
        let p = detect(LangChoice::Auto, "a.fish", "#!/bin/bash");
        assert_eq!((p.lang, p.basis), (Lang::Fish, Basis::Extension));
    }

    #[test]
    fn explicit_choice_wins_over_extension_and_shebang() {
        let p = detect(LangChoice::Bash, "a.fish", "#!/usr/bin/env fish");
        assert_eq!((p.lang, p.basis), (Lang::Bash, Basis::Option));
        let p = detect(LangChoice::Fish, "a.sh", "#!/bin/bash");
        assert_eq!((p.lang, p.basis), (Lang::Fish, Basis::Option));
        // 指定があれば、未対応のシバンでも警告しない
        assert_eq!(detect(LangChoice::Fish, "x", "#!/usr/bin/zsh").warning, None);
    }

    #[test]
    fn no_shebang_means_bash_by_default() {
        for line in ["", "echo hi", "# comment", "#!"] {
            let p = detect(LangChoice::Auto, "jj-release", line);
            assert_eq!(
                (p.lang, p.basis, p.warning),
                (Lang::Bash, Basis::Default, None),
                "{line:?}"
            );
        }
    }

    #[test]
    fn unsupported_interpreter_falls_back_to_bash_with_a_warning() {
        let p = detect(LangChoice::Auto, "tool", "#!/usr/bin/env zsh");
        assert_eq!((p.lang, p.basis), (Lang::Bash, Basis::Default));
        let w = p.warning.expect("警告が出る");
        assert!(w.contains("zsh") && w.contains("--lang"), "{w}");
        // 拡張子で決まるなら、シバンは見ない(警告も出さない)
        assert_eq!(detect(LangChoice::Auto, "tool.sh", "#!/usr/bin/env zsh").warning, None);
    }

    #[test]
    fn pick_never_looks_at_the_shebang() {
        assert_eq!(LangChoice::Auto.pick(Path::new("jj-release")), Lang::Bash);
    }

    #[test]
    fn basis_names_are_distinct_for_the_error_message() {
        let all = [Basis::Option, Basis::Extension, Basis::Shebang, Basis::Default];
        let names: std::collections::HashSet<_> = all.iter().map(|b| b.describe()).collect();
        assert_eq!(names.len(), all.len());
    }
}
