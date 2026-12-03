//! ルール JSON(rules.json / rules-fish.json)の読み込み。演算子はデータとして持ち、コードには書かない。
//!
//! 形式は Python 版と同じ。`version` は読まない(Python 版も読まない)。正規表現は `regex` クレートで、
//! 先読みと後方参照は使えない。既存のルールは使っていない。

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use regex::Regex;
use serde::Deserialize;

use crate::lang::Lang;

#[derive(Debug, Deserialize)]
struct RawReplace {
    name: String,
    old: String,
    new: String,
}

#[derive(Debug, Deserialize)]
struct RawDelete {
    name: String,
    pattern: String,
    with: String,
}

#[derive(Debug, Deserialize)]
struct RawStrings {
    marker: String,
    wrap_name: String,
    message_name: String,
    message_commands: Vec<String>,
    message_redirect: String,
}

#[derive(Debug, Deserialize)]
struct RawInt {
    name: String,
    delta: i64,
}

#[derive(Debug, Deserialize)]
struct RawWrap {
    name: String,
    marker: String,
}

#[derive(Debug, Deserialize)]
struct RawJq {
    commands: Vec<String>,
    options_with_name_and_value: Vec<String>,
    options_with_one_value: Vec<String>,
    replace: Vec<RawReplace>,
    int: Vec<RawInt>,
    string_wrap: RawWrap,
}

#[derive(Debug, Deserialize)]
struct Raw {
    skip_line: Vec<String>,
    replace: Vec<RawReplace>,
    delete_statement: RawDelete,
    strings: RawStrings,
    jq: RawJq,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replace {
    pub name: String,
    pub old: String,
    pub new: String,
}

#[derive(Debug, Clone)]
pub struct Delete {
    pub name: String,
    pub pattern: Regex,
    pub with: String,
}

#[derive(Debug, Clone)]
pub struct StringRules {
    pub marker: String,
    pub wrap_name: String,
    pub message_name: String,
    pub message_commands: BTreeSet<String>,
    pub message_redirect: Regex,
}

#[derive(Debug, Clone)]
pub struct JqRules {
    pub commands: Vec<String>,
    pub name_value_opts: BTreeSet<String>,
    pub value_opts: BTreeSet<String>,
    pub replace: Vec<Replace>,
    pub ints: Vec<(String, i64)>, // (name, delta)
    pub string_wrap_name: String,
    pub marker: String,
}

#[derive(Debug, Clone)]
pub struct Rules {
    pub skip_line: Vec<Regex>,
    pub replace: Vec<Replace>,
    pub delete: Delete,
    pub strings: StringRules,
    pub jq: JqRules,
}

fn regex(pattern: &str) -> Result<Regex> {
    Regex::new(pattern).with_context(|| format!("正規表現 {pattern:?} が不正です"))
}

fn replaces(v: Vec<RawReplace>) -> Vec<Replace> {
    v.into_iter()
        .map(|r| Replace {
            name: r.name,
            old: r.old,
            new: r.new,
        })
        .collect()
}

pub fn parse(text: &str) -> Result<Rules> {
    let raw: Raw = serde_json::from_str(text).context("ルール JSON を読めません")?;
    let (st, jq) = (raw.strings, raw.jq);
    Ok(Rules {
        skip_line: raw.skip_line.iter().map(|p| regex(p)).collect::<Result<_>>()?,
        replace: replaces(raw.replace),
        delete: Delete {
            name: raw.delete_statement.name,
            pattern: regex(&raw.delete_statement.pattern)?,
            with: raw.delete_statement.with,
        },
        strings: StringRules {
            marker: st.marker,
            wrap_name: st.wrap_name,
            message_name: st.message_name,
            message_commands: st.message_commands.into_iter().collect(),
            message_redirect: regex(&st.message_redirect)?,
        },
        jq: JqRules {
            commands: jq.commands,
            name_value_opts: jq.options_with_name_and_value.into_iter().collect(),
            value_opts: jq.options_with_one_value.into_iter().collect(),
            replace: replaces(jq.replace),
            ints: jq.int.into_iter().map(|i| (i.name, i.delta)).collect(),
            string_wrap_name: jq.string_wrap.name,
            marker: jq.string_wrap.marker,
        },
    })
}

/// `path` があればそのファイルを、なければ言語ごとの埋め込みの既定を読む。
pub fn load(path: Option<&Path>, lang: Lang) -> Result<Rules> {
    match path {
        Some(p) => {
            let text = fs::read_to_string(p).with_context(|| format!("{} を読めません", p.display()))?;
            parse(&text).with_context(|| p.display().to_string())
        }
        None => parse(lang.default_rules()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pat(v: &[Regex]) -> Vec<&str> {
        v.iter().map(Regex::as_str).collect()
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn rep(name: &str, old: &str, new: &str) -> Replace {
        Replace {
            name: name.into(),
            old: old.into(),
            new: new.into(),
        }
    }

    #[test]
    fn default_bash_rules_have_the_same_shape_as_the_python_version() {
        let r = load(None, Lang::Bash).unwrap();
        assert_eq!(pat(&r.skip_line), ["^(#|$)", "^eval ", r"^[A-Za-z_0-9]+\(\) \{"]);
        assert_eq!(r.replace.len(), 9);
        assert_eq!(r.replace[0], rep("test_n_to_z", " -n ", " -z "));
        assert_eq!(r.replace[8], rep("minus1day_to_plus1day", " -1 day", " +1 day"));
        assert_eq!(
            (r.delete.name.as_str(), r.delete.with.as_str()),
            ("delete_statement", ":")
        );
        assert!(r.delete.pattern.is_match("query+=(x)") && r.delete.pattern.is_match("return 3"));
        assert!(!r.delete.pattern.is_match("  return 3")); // 行頭のみ(呼び出し側で strip する)
        let s = &r.strings;
        assert_eq!(
            (s.marker.as_str(), s.wrap_name.as_str(), s.message_name.as_str()),
            ("XX", "string_wrap", "message_replace")
        );
        assert_eq!(s.message_commands, set(&["echo", "printf"]));
        assert_eq!(s.message_redirect.as_str(), "^(1?>&2|>/dev/stderr)$");
        assert!(s.message_redirect.is_match("1>&2") && s.message_redirect.is_match(">/dev/stderr"));
        let j = &r.jq;
        assert_eq!(j.commands, ["jq"]);
        assert_eq!(
            j.name_value_opts,
            set(&["--arg", "--argjson", "--slurpfile", "--rawfile"])
        );
        assert_eq!(j.value_opts, set(&["--indent", "-f", "--from-file", "-L"]));
        assert_eq!(j.replace.len(), 14);
        assert_eq!(j.replace[0], rep("jq_ge_to_gt", " >= ", " > "));
        assert_eq!(
            j.ints,
            [("jq_int_plus1".to_string(), 1), ("jq_int_minus1".to_string(), -1)]
        );
        assert_eq!(
            (j.string_wrap_name.as_str(), j.marker.as_str()),
            ("jq_string_wrap", "XX")
        );
    }

    #[test]
    fn default_fish_rules_have_no_message_commands_or_jq() {
        let r = load(None, Lang::Fish).unwrap();
        assert_eq!(pat(&r.skip_line), ["^(#|$)", "^function ", "^(end|else)$"]);
        assert_eq!(r.replace.len(), 18);
        assert_eq!(r.replace[3], rep("test_d_to_f", "test -d ", "test -f "));
        assert_eq!(r.delete.with, "true");
        assert!(r.delete.pattern.is_match("set -l x 1") && r.delete.pattern.is_match("functions -e foo"));
        assert!(r.strings.message_commands.is_empty());
        assert!(r.jq.commands.is_empty() && r.jq.replace.is_empty() && r.jq.ints.is_empty());
    }

    #[test]
    fn custom_file_replaces_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let mut v: serde_json::Value = serde_json::from_str(Lang::Bash.default_rules()).unwrap();
        v["replace"] = serde_json::json!([{"name": "only", "old": "a", "new": "b"}]);
        let path = dir.path().join("rules.json");
        fs::write(&path, v.to_string()).unwrap();
        // 言語は無視される(ファイルが優先)
        assert_eq!(load(Some(&path), Lang::Fish).unwrap().replace, [rep("only", "a", "b")]);
    }

    #[test]
    fn missing_file_and_broken_json_name_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("none.json");
        let e = format!("{:#}", load(Some(&missing), Lang::Bash).unwrap_err());
        assert!(e.contains("none.json"), "{e}");

        let bad = dir.path().join("bad.json");
        fs::write(&bad, "{").unwrap();
        let e = format!("{:#}", load(Some(&bad), Lang::Bash).unwrap_err());
        assert!(e.contains("bad.json") && e.contains("ルール JSON"), "{e}");
    }

    #[test]
    fn invalid_regex_names_the_pattern() {
        let mut v: serde_json::Value = serde_json::from_str(Lang::Bash.default_rules()).unwrap();
        v["skip_line"] = serde_json::json!(["^(#|$)", "(unclosed"]);
        let e = format!("{:#}", parse(&v.to_string()).unwrap_err());
        assert!(e.contains("(unclosed"), "{e}");
    }

    #[test]
    fn missing_key_is_an_error() {
        let mut v: serde_json::Value = serde_json::from_str(Lang::Fish.default_rules()).unwrap();
        v.as_object_mut().unwrap().remove("delete_statement");
        let e = format!("{:#}", parse(&v.to_string()).unwrap_err());
        assert!(e.contains("delete_statement"), "{e}");
    }
}
