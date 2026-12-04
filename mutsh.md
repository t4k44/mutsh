This file is a merged representation of a subset of the codebase, containing specifically included files, combined into a single document by Repomix.

# File Summary

## Purpose
This file contains a packed representation of a subset of the repository's contents that is considered the most important context.
It is designed to be easily consumable by AI systems for analysis, code review,
or other automated processes.

## File Format
The content is organized as follows:
1. This summary section
2. Repository information
3. Directory structure
4. Repository files (if enabled)
5. Multiple file entries, each consisting of:
  a. A header with the file path (## File: path/to/file)
  b. The full contents of the file in a code block

## Usage Guidelines
- This file should be treated as read-only. Any changes should be made to the
  original repository files, not this packed version.
- When processing this file, use the file path to distinguish
  between different files in the repository.
- Be aware that this file may contain sensitive information. Handle it with
  the same level of security as you would the original repository.

## Notes
- Some files may have been excluded based on .gitignore rules and Repomix's configuration
- Binary files are not included in this packed representation. Please refer to the Repository Structure section for a complete list of file paths, including binary files
- Only files matching these patterns are included: README.md, Cargo.toml, src/*.rs, rules/*.json, tools/*, examples/dump_analysis.rs, tests/**/*
- Files matching patterns in .gitignore are excluded
- Files matching default ignore patterns are excluded
- Files are sorted by Git change count (files with more changes are at the bottom)

# Directory Structure
```
examples/
  dump_analysis.rs
rules/
  rules-fish.json
  rules.json
src/
  cli.rs
  lang.rs
  lib.rs
  main.rs
  rules.rs
  syntax.rs
tests/
  fixtures/
    analysis/
      broken.sh
      edge.fish
      edge.sh
      ftest.fish
      jqdemo.sh
      test_tiny.fish
      tiny.fish
      tiny.sh
  golden/
    analysis/
      broken.sh.json
      edge.fish.json
      edge.sh.json
      ftest.fish.json
      jqdemo.sh.json
      test_tiny.fish.json
      tiny.fish.json
      tiny.sh.json
  analysis_golden.rs
  cli.rs
tools/
  compare_analysis.fish
  regen_golden.fish
Cargo.toml
README.md
```

# Files

## File: examples/dump_analysis.rs
```rust
//! 解析結果(コメント・文字列・jq の位置)を JSON で出す。Python 版の `tools/dump_analysis.py` と同じ形。
//!
//!     cargo run --example dump_analysis -- FILE [--lang auto|bash|fish] [--rules PATH]

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use mutsh::lang::LangChoice;
use mutsh::{rules, syntax};

#[derive(Parser)]
struct Args {
    file: PathBuf,
    #[arg(long, value_enum, default_value_t = LangChoice::Auto)]
    lang: LangChoice,
    #[arg(long)]
    rules: Option<PathBuf>,
}

fn main() -> Result<()> {
    let a = Args::parse();
    let text = fs::read_to_string(&a.file).with_context(|| format!("{} を読めません", a.file.display()))?;
    let lang = a.lang.pick(&a.file);
    let rules = rules::load(a.rules.as_deref(), lang)?;
    let info = lang.analyze(&text, &rules)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&syntax::dump_json(&text, lang.name(), &info))?
    );
    Ok(())
}
```

## File: rules/rules-fish.json
```json
{
  "version": 1,
  "skip_line": [
    "^(#|$)",
    "^function ",
    "^(end|else)$"
  ],
  "replace": [
    {"name": "test_n_to_z", "old": " -n ", "new": " -z "},
    {"name": "test_z_to_n", "old": " -z ", "new": " -n "},
    {"name": "test_f_to_d", "old": "test -f ", "new": "test -d "},
    {"name": "test_d_to_f", "old": "test -d ", "new": "test -f "},
    {"name": "and_to_or", "old": " && ", "new": " || "},
    {"name": "or_to_and", "old": " || ", "new": " && "},
    {"name": "and_cmd_to_or", "old": "; and ", "new": "; or "},
    {"name": "or_cmd_to_and", "old": "; or ", "new": "; and "},
    {"name": "not_removed_if", "old": "if not ", "new": "if "},
    {"name": "not_removed_and", "old": "; and not ", "new": "; and "},
    {"name": "return1_to_return0", "old": "return 1", "new": "return 0"},
    {"name": "return0_to_return1", "old": "return 0", "new": "return 1"},
    {"name": "eq_to_ne", "old": " -eq ", "new": " -ne "},
    {"name": "ne_to_eq", "old": " -ne ", "new": " -eq "},
    {"name": "gt_to_lt", "old": " -gt ", "new": " -lt "},
    {"name": "lt_to_gt", "old": " -lt ", "new": " -gt "},
    {"name": "str_eq_to_ne", "old": " = ", "new": " != "},
    {"name": "plus1_to_plus2", "old": " + 1", "new": " + 2"}
  ],
  "delete_statement": {
    "name": "delete_statement",
    "pattern": "^(return |echo |set -[lgxe]+ |functions -e )",
    "with": "true"
  },
  "strings": {
    "marker": "XX",
    "wrap_name": "string_wrap",
    "message_name": "message_replace",
    "message_commands": [],
    "message_redirect": "^$"
  },
  "jq": {
    "commands": [],
    "options_with_name_and_value": [],
    "options_with_one_value": [],
    "replace": [],
    "int": [],
    "string_wrap": {"name": "jq_string_wrap", "marker": "XX"}
  }
}
```

## File: rules/rules.json
```json
{
  "version": 1,
  "skip_line": [
    "^(#|$)",
    "^eval ",
    "^[A-Za-z_0-9]+\\(\\) \\{"
  ],
  "replace": [
    {
      "name": "test_n_to_z",
      "old": " -n ",
      "new": " -z "
    },
    {
      "name": "test_z_to_n",
      "old": " -z ",
      "new": " -n "
    },
    {
      "name": "and_to_or",
      "old": " && ",
      "new": " || "
    },
    {
      "name": "or_to_and",
      "old": " || ",
      "new": " && "
    },
    {
      "name": "return1_to_return0",
      "old": "return 1",
      "new": "return 0"
    },
    {
      "name": "eq_to_ne",
      "old": " == ",
      "new": " != "
    },
    {
      "name": "gt_to_lt",
      "old": " > ",
      "new": " < "
    },
    {
      "name": "plus1_to_plus2",
      "old": " + 1",
      "new": " + 2"
    },
    {
      "name": "minus1day_to_plus1day",
      "old": " -1 day",
      "new": " +1 day"
    }
  ],
  "delete_statement": {
    "name": "delete_statement",
    "pattern": "^(query\\+=|\\[\\[.*\\]\\] && query\\+=|return |echo |ret=|argc_[a-z_]+=)",
    "with": ":"
  },
  "strings": {
    "marker": "XX",
    "wrap_name": "string_wrap",
    "message_name": "message_replace",
    "message_commands": [
      "echo",
      "printf"
    ],
    "message_redirect": "^(1?>&2|>/dev/stderr)$"
  },
  "jq": {
    "commands": [
      "jq"
    ],
    "options_with_name_and_value": [
      "--arg",
      "--argjson",
      "--slurpfile",
      "--rawfile"
    ],
    "options_with_one_value": [
      "--indent",
      "-f",
      "--from-file",
      "-L"
    ],
    "replace": [
      {
        "name": "jq_ge_to_gt",
        "old": " >= ",
        "new": " > "
      },
      {
        "name": "jq_gt_to_ge",
        "old": " > ",
        "new": " >= "
      },
      {
        "name": "jq_le_to_lt",
        "old": " <= ",
        "new": " < "
      },
      {
        "name": "jq_lt_to_le",
        "old": " < ",
        "new": " <= "
      },
      {
        "name": "jq_eq_to_ne",
        "old": " == ",
        "new": " != "
      },
      {
        "name": "jq_ne_to_eq",
        "old": " != ",
        "new": " == "
      },
      {
        "name": "jq_and_to_or",
        "old": " and ",
        "new": " or "
      },
      {
        "name": "jq_or_to_and",
        "old": " or ",
        "new": " and "
      },
      {
        "name": "jq_add_to_sub",
        "old": " + ",
        "new": " - "
      },
      {
        "name": "jq_sub_to_add",
        "old": " - ",
        "new": " + "
      },
      {
        "name": "jq_mul_to_div",
        "old": " * ",
        "new": " / "
      },
      {
        "name": "jq_div_to_mul",
        "old": " / ",
        "new": " * "
      },
      {
        "name": "jq_floor_to_ceil",
        "old": " | floor",
        "new": " | ceil"
      },
      {
        "name": "jq_ceil_to_floor",
        "old": " | ceil",
        "new": " | floor"
      }
    ],
    "int": [
      {
        "name": "jq_int_plus1",
        "delta": 1
      },
      {
        "name": "jq_int_minus1",
        "delta": -1
      }
    ],
    "string_wrap": {
      "name": "jq_string_wrap",
      "marker": "XX"
    }
  }
}
```

## File: src/cli.rs
```rust
//! CLI の定義。Python 版(typer)の run / list / report / ignore と同じオプションにする。
//!
//! 真偽値の対(`--pragma/--no-pragma`、`--abort/--no-abort`)は、既定と逆にする側だけを持つ
//! (`--no-pragma`、`--no-abort`)。補完は `--install-completion` ではなく `mutsh completion <SHELL>`。

use std::path::PathBuf;
use std::thread::available_parallelism;

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use crate::lang::LangChoice;

/// root からの相対パス。Python 版 0.3.1 と同じ置き場所。
pub const RESULTS: &str = "tests/mutate-results.json";
pub const LEDGER: &str = "tests/.mutate-ignore.json";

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RunnerChoice {
    /// テストのパスで決める(.bats なら bats、それ以外は ftest)
    Auto,
    Bats,
    Ftest,
}

#[derive(Debug, Parser)]
#[command(name = "mutsh", version, about = "bash / fish スクリプト用ミューテーションテスト")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// mutant を作るだけで、テストは実行しない
    List(ListArgs),
    /// mutant を作り、テスト(bats / ftest)を回して killed / survived を数える
    Run(RunArgs),
    /// 結果 JSON を表示する(nvim -q (mutsh report --quickfix | psub))
    Report(ReportArgs),
    /// mutant を等価として台帳に記録する。次回から実行せず、score にも含めない
    Ignore(IgnoreArgs),
    /// シェルの補完スクリプトを標準出力に出す
    Completion { shell: Shell },
}

/// list と run に共通の、mutant の作り方。
#[derive(Debug, Args)]
pub struct GenArgs {
    /// 演算子ごとに最初の1か所だけ(mutate.fish 互換)
    #[arg(long)]
    pub first_only: bool,
    /// rules.json を差し替える
    #[arg(long, value_name = "PATH")]
    pub rules: Option<PathBuf>,
    /// `# mutate: skip` を無視して全部回す
    #[arg(long)]
    pub no_pragma: bool,
    /// 文字列の変異。data=URL・キー・書式など / all=echo・printf のメッセージも
    #[arg(long, value_enum, default_value_t = Strings::None)]
    pub strings: Strings,
    /// jq プログラムの変異。ops=jq 用の演算子を当てる
    #[arg(long, value_enum, default_value_t = JqMode::Skip)]
    pub jq: JqMode,
    /// 言語。auto は拡張子で決める(.fish は fish)
    #[arg(long, value_enum, default_value_t = LangChoice::Auto)]
    pub lang: LangChoice,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// 変異させるスクリプト(bash / fish)
    pub target: PathBuf,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    #[command(flatten)]
    pub generate: GenArgs,
}

fn default_jobs() -> usize {
    available_parallelism().map_or(1, |n| n.get()).min(4)
}

#[derive(Debug, Args)]
pub struct RunArgs {
    /// 変異させるスクリプト(bash / fish)
    pub target: PathBuf,
    /// テスト(.bats、または ftest のファイル / ディレクトリ)
    pub tests: PathBuf,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// 並列数
    #[arg(short, long, default_value_t = default_jobs())]
    pub jobs: usize,
    /// 1 mutant の上限秒。0 なら max(30, ベースライン×10)
    #[arg(long, default_value_t = 0.0)]
    pub timeout: f64,
    /// 結果 JSON(既定: <root>/tests/mutate-results.json)
    #[arg(long = "out", value_name = "PATH")]
    pub results: Option<PathBuf>,
    /// 等価台帳(既定: <root>/tests/.mutate-ignore.json)
    #[arg(long, value_name = "PATH")]
    pub ledger: Option<PathBuf>,
    /// 前回の survived と新しい mutant だけ回す
    #[arg(short = 'R', long)]
    pub rerun: bool,
    /// 対象行 例: 100-150 / 42
    #[arg(long, value_name = "RANGE")]
    pub lines: Option<String>,
    /// テストを最初の失敗で止めない(既定は止める。ランナーが対応していれば)
    #[arg(long)]
    pub no_abort: bool,
    #[command(flatten)]
    pub generate: GenArgs,
    /// score がこれ未満なら終了コード1
    #[arg(long, value_name = "SCORE")]
    pub fail_under: Option<f64>,
    /// 遅い mutant と、遅いテスト(ベースライン)の上位N件を表示
    #[arg(long, default_value_t = 0, value_name = "N")]
    pub slowest: usize,
    /// テストランナー。auto は .bats なら bats、それ以外は ftest
    #[arg(long, value_enum, default_value_t = RunnerChoice::Auto)]
    pub runner: RunnerChoice,
}

#[derive(Debug, Args)]
pub struct ReportArgs {
    /// 結果 JSON(既定: <root>/tests/mutate-results.json)
    pub file: Option<PathBuf>,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// neovim の quickfix 形式で survived を出す
    #[arg(long)]
    pub quickfix: bool,
    /// 遅い mutant と、遅いテスト(ベースライン)の上位N件を表示
    #[arg(long, default_value_t = 0, value_name = "N")]
    pub slowest: usize,
}

#[derive(Debug, Args)]
pub struct IgnoreArgs {
    /// mutant の ID(report で確認)
    pub mutant_id: String,
    /// 等価と判断した理由
    #[arg(long)]
    pub reason: String,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// 結果 JSON(既定: <root>/tests/mutate-results.json)
    #[arg(long, value_name = "PATH")]
    pub results: Option<PathBuf>,
    /// 等価台帳(既定: <root>/tests/.mutate-ignore.json)
    #[arg(long, value_name = "PATH")]
    pub ledger: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn defaults_match_the_python_version() {
        let c = Cli::try_parse_from(["mutsh", "run", "t.sh", "t.bats"]).unwrap();
        let Command::Run(r) = c.command else { panic!("run") };
        assert_eq!(
            (r.generate.strings, r.generate.jq, r.generate.lang, r.runner),
            (Strings::None, JqMode::Skip, LangChoice::Auto, RunnerChoice::Auto)
        );
        assert!(!r.no_abort && !r.generate.no_pragma && !r.rerun && !r.generate.first_only);
        assert_eq!((r.timeout, r.slowest, r.fail_under), (0.0, 0, None));
        assert!((1..=4).contains(&r.jobs));
        assert!(r.results.is_none() && r.ledger.is_none() && r.lines.is_none());
    }

    #[test]
    fn short_flags_and_value_enums() {
        let c = Cli::try_parse_from([
            "mutsh",
            "run",
            "t.fish",
            "tests",
            "-j",
            "2",
            "-R",
            "--jq",
            "ops",
            "--strings",
            "all",
            "--runner",
            "ftest",
        ])
        .unwrap();
        let Command::Run(r) = c.command else { panic!("run") };
        assert_eq!(
            (r.jobs, r.rerun, r.generate.jq, r.generate.strings, r.runner),
            (2, true, JqMode::Ops, Strings::All, RunnerChoice::Ftest)
        );
    }

    #[test]
    fn ignore_requires_a_reason() {
        assert!(Cli::try_parse_from(["mutsh", "ignore", "abc123"]).is_err());
        assert!(Cli::try_parse_from(["mutsh", "ignore", "abc123", "--reason", "等価"]).is_ok());
    }

    #[test]
    fn report_file_is_optional() {
        let c = Cli::try_parse_from(["mutsh", "report", "--quickfix"]).unwrap();
        let Command::Report(r) = c.command else {
            panic!("report")
        };
        assert!(r.file.is_none() && r.quickfix);
    }
}
```

## File: src/lib.rs
```rust
//! mutsh: bash / fish スクリプト用のミューテーションテスト。
//!
//! バイナリ(`main.rs`)は薄いままにして、処理は lib に置く。統合テストと `examples/` からも使える。

pub mod cli;
pub mod lang;
pub mod rules;
pub mod syntax;
```

## File: src/rules.rs
```rust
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
```

## File: src/syntax.rs
```rust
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
        if let Some(p) = prog.filter(|p| p.end_byte() >= p.start_byte() + 2) {
            programs.push(JqProgram {
                start: p.start_byte() + 1,
                end: p.end_byte() - 1,
                variables,
            });
            program_keys.insert((p.start_byte(), p.end_byte()));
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
                    let after_var = idx > 0 && kids[idx - 1].kind() == "simple_expansion";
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
}
```

## File: tests/fixtures/analysis/broken.sh
```bash
#!/usr/bin/env bash
# 壊れた入力でも落ちない
echo "closed" >&2
jq -r '.a | select(. >= 2
echo "unterminated 日本語
```

## File: tests/fixtures/analysis/edge.fish
```fish
#!/usr/bin/env fish
# 日本語のコメント: 位置は文字単位に直す
function greet --description '挨拶する'
    set -l name 世界 # 行末コメント
    echo "こんにちは、$name!"
    echo '生の文字列 # コメントではない'
    echo "a#b"
    echo \# escaped
    if test -n "$name"; and not test -z "$name"
        return 0
    end
    switch $name
        case 世界
            echo hit
        case '*'
            echo other
    end
    for x in a b c
        echo $x # loop comment
    end
    set -l files (string split ',' -- "$argv[1]")
    begin
        echo inner
    end
    echo "$name" | string upper
    # mutate: skip
    echo skipped
    echo trailing # mutate: skip
    return 1
end
```

## File: tests/fixtures/analysis/edge.sh
```bash
#!/usr/bin/env bash
# 日本語のコメント: 位置は文字単位に直す
set -euo pipefail

name="世界"   # 行末コメント
greeting="こんにちは、$name!"
echo "$greeting"             # 日本語の文字列と変数展開
echo "名前: $name です" >&2  # stderr のメッセージ
echo "ok" 1>&2
echo "dev" >/dev/stderr
echo "stdout は data"
printf '%s\n' "表示: $name" >&2
printf 'raw %s\n' "$name"
echo ''
echo 'raw 日本語'
echo "# 文字列の中の # はコメントではない"
echo 'it'"'"'s'
echo $'ansi\tc'
url="https://example.com/api?x=$name&y=1"
curl -s "$url" -H "Accept: application/json"

# jq の呼び出し
items='[1,2,3]'
jq -r '.[] | select(. >= 2)' <<<"$items"
jq --arg a "$name" --argjson n 3 'map(. + $n)' <<<"$items"
jq --indent 2 -L lib '.a' file.json
jq -f prog.jq data.json
jq . data.json
jq ".double_quoted" <<<"$items"
jq --arg only
jq -r
state=$(jq -r --argjson limit "$n" 'length as $x | if $x > $limit then "full" else "partial" end' <<<"$items")
cat <<EOF
heredoc 内の "文字列" と # コメント風
EOF
cat <<'EOF'
quoted heredoc
EOF
if [[ "$name" == "世界" ]]; then
  echo "match"   # then
fi
case "$name" in
  "世界") echo "world" ;;
  *) echo 'other' ;;
esac
arr=("a b" 'c d' "$name")
echo "${arr[0]}"
f() { echo "in function" >&2; }
echo "$(echo "nested $name")" >&2
echo "${name}suffix" "pre${name}" "$name$name" "a $name b"
```

## File: tests/fixtures/analysis/ftest.fish
```fish
function ftest --description '指定ディレクトリ内の test_*.fish または指定テストファイルを実行する'
    set -l scrname "ftest"
    set -l scr_ver "0.1.1"

    argparse -n $scrname 'h/help' 'V/version' 'abort' -- $argv
    or return 1

    if set -q _flag_help
        echo "Usage: $scrname [-h|--help] [-V|--version] [--abort] [target...]"
        echo ""
        echo "Options:"
        echo "  -h, --help     このヘルプを表示します"
        echo "  -V, --version  バージョンを表示します"
        echo "      --abort    最初の FAIL で実行を中断します（終了ステータスは 1）"
        echo ""
        echo "Arguments:"
        echo "  target         テストディレクトリ（デフォルト: ./tests）または .fish ファイル（複数指定可）"
        return 0
    end

    if set -q _flag_version
        echo "$scrname: $scr_ver"
        return 0
    end

    # ターゲットの検証は、ヘルパー関数を定義する前に行う（早期 return で何も残さないため）
    set -l targets $argv
    test (count $targets) -eq 0; and set targets ./tests
    set -l test_files

    for target in $targets
        set -l resolved (path resolve "$target")

        if test -f "$resolved"
            set -a test_files "$resolved"
        else if test -d "$resolved"
            set -l dir_tests "$resolved"/test_*.fish
            if test (count $dir_tests) -eq 0
                echo "No test_*.fish files found in: $resolved" >&2
                return 1
            end
            set -a test_files $dir_tests
        else
            echo "Test target not found: $target" >&2
            return 1
        end
    end

    set -g __ftest_pass_count 0
    set -g __ftest_fail_count 0

    function __ftest_pass --argument-names label
        set -g __ftest_pass_count (math $__ftest_pass_count + 1)
        echo (set_color green)"  PASS"(set_color normal) " $label"
    end

    function __ftest_fail --argument-names label
        set -l detail $argv[2..-1]
        set -g __ftest_fail_count (math $__ftest_fail_count + 1)
        echo (set_color red)"  FAIL"(set_color normal) " $label" >&2
        for line in $detail
            echo "    $line" >&2
        end
    end

    function assert_eq --argument-names expected actual label
        if test "$expected" = "$actual"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected: $expected" "actual  : $actual"
        end
    end

    function assert_status --argument-names expected_code actual_code label
        if not string match -qr -- '^-?\d+$' "$expected_code"; or not string match -qr -- '^-?\d+$' "$actual_code"
            __ftest_fail "$label" "ステータスは整数で指定してください" "expected status: $expected_code" "actual status  : $actual_code"
        else if test "$expected_code" -eq "$actual_code"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected status: $expected_code" "actual status  : $actual_code"
        end
    end

    function assert_contains --argument-names needle haystack label
        # needle はリテラルとして扱う（* ? [ をグロブ解釈しない）
        set -l pattern (string escape --style=regex -- "$needle")
        if string match -qr -- "$pattern" "$haystack"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected substring: $needle" "in actual         : $haystack"
        end
    end

    function assert_empty --argument-names actual label
        if test -z "$actual"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected empty, but got: $actual"
        end
    end

    function assert_not_empty --argument-names actual label
        if test -n "$actual"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected non-empty, but got empty"
        end
    end

    for f in $test_files
        if set -q _flag_abort; and test $__ftest_fail_count -gt 0
            break
        end

        echo (set_color blue)(basename $f)":"(set_color normal)

        set -l syntax_err (fish --no-execute "$f" 2>&1 | string collect)
        if test $pipestatus[1] -ne 0
            __ftest_fail "構文チェック失敗: "(basename $f) "fish --no-execute でエラーが発生しました" (string split \n -- "$syntax_err")
            continue
        end

        functions -q setup;    and functions -e setup
        functions -q teardown; and functions -e teardown

        # source 前の test_* を控え、差分（このファイルが定義したもの）だけを実行・削除する
        set -l funcs_before (functions -n | string match -r '^test_\S+')

        source "$f"

        set -l file_test_funcs
        for fn in (functions -n | string match -r '^test_\S+')
            contains -- $fn $funcs_before; or set -a file_test_funcs $fn
        end

        for fn in $file_test_funcs
            if set -q _flag_abort; and test $__ftest_fail_count -gt 0
                break
            end

            set -l asserts_before (math $__ftest_pass_count + $__ftest_fail_count)
            functions -q setup; and setup
            $fn
            functions -q teardown; and teardown

            # アサーションが1件も実行されていない = 途中で異常終了した可能性がある
            if test (math $__ftest_pass_count + $__ftest_fail_count) -eq $asserts_before
                __ftest_fail "$fn" "アサーションが1件も実行されませんでした"
            end
        end

        if test (count $file_test_funcs) -gt 0
            functions -e $file_test_funcs
        end
    end

    echo "---"
    echo "Passed: $__ftest_pass_count, Failed: $__ftest_fail_count"

    set -l rc 0
    test $__ftest_fail_count -gt 0; and set rc 1

    # 成功・失敗にかかわらず後片付けする
    functions -e setup teardown __ftest_pass __ftest_fail assert_eq assert_status assert_contains assert_empty assert_not_empty
    set -e __ftest_pass_count __ftest_fail_count

    return $rc
end
```

## File: tests/fixtures/analysis/jqdemo.sh
```bash
#!/usr/bin/env bash
# jq と文字列の変異を試す題材。stderr のメッセージ("checked")は、わざと確かめていない
items="$1"
limit="${2:-3}"
state=$(jq -r --argjson limit "$limit" 'length as $n | if $n > $limit then "full" else "partial" end' <<<"$items")
echo "state=$state"
echo "checked" >&2
```

## File: tests/fixtures/analysis/test_tiny.fish
```fish
set -g tiny_fish (path resolve (status dirname)/../tiny.fish)
source $tiny_fish

function test_greets_with_the_name
    set -l out (tiny Bob)
    assert_eq "hello, Bob" "$out[1]" "名前を渡すと挨拶する"
end

function test_no_args_prints_usage_and_returns_2
    set -l err (tiny 2>&1 >/dev/null)
    set -l code $status
    assert_status 2 $code "名前なしは終了コード2"
    assert_contains "usage: tiny" "$err" "名前なしは使い方を出す"
end

function test_extra_is_printed
    set -l out (tiny Bob X)
    assert_eq "extra=X" "$out[1]" "第2引数があれば extra を出す"
end
```

## File: tests/fixtures/analysis/tiny.fish
```fish
function tiny
    if test (count $argv) -eq 0
        echo "usage: tiny NAME [EXTRA] [N]" >&2
        return 2
    end
    set -l name $argv[1]
    set -l count 1
    test -n "$argv[2]"; and test -n "$name"; and echo "extra=$argv[2]"
    set count (math $count + 1)
    echo "hello, $name"
    echo "count=$count"
end
```

## File: tests/fixtures/analysis/tiny.sh
```bash
#!/usr/bin/env bash
# 小さな題材。テストはわざと弱くしてある(count 周りは確かめていない)
name="$1"
if [[ -z "$name" ]]; then
  echo "usage: tiny.sh NAME" >&2
  exit 2
fi
[[ -n "$name" ]] && [[ -n "$2" ]] && echo "extra=$2"
count=$(( ${3:-1} + 1 ))
echo "hello $name"
echo "count=$count"
```

## File: tests/golden/analysis/broken.sh.json
```json
{
  "comments": [
    {
      "end": 19,
      "start": 0
    },
    {
      "end": 33,
      "start": 20
    }
  ],
  "fragments": [
    {
      "after_var": false,
      "end": 46,
      "kind": "message",
      "start": 40
    }
  ],
  "jq_programs": [],
  "lang": "bash"
}
```

## File: tests/golden/analysis/edge.fish.json
```json
{
  "comments": [
    {
      "end": 19,
      "start": 0
    },
    {
      "end": 42,
      "start": 20
    },
    {
      "end": 106,
      "start": 98
    },
    {
      "end": 418,
      "start": 404
    },
    {
      "end": 564,
      "start": 550
    },
    {
      "end": 614,
      "start": 600
    }
  ],
  "fragments": [],
  "jq_programs": [],
  "lang": "fish"
}
```

## File: tests/golden/analysis/edge.sh.json
```json
{
  "comments": [
    {
      "end": 19,
      "start": 0
    },
    {
      "end": 42,
      "start": 20
    },
    {
      "end": 82,
      "start": 74
    },
    {
      "end": 150,
      "start": 136
    },
    {
      "end": 191,
      "start": 176
    },
    {
      "end": 489,
      "start": 479
    },
    {
      "end": 970,
      "start": 964
    }
  ],
  "fragments": [
    {
      "after_var": false,
      "end": 70,
      "kind": "data",
      "start": 68
    },
    {
      "after_var": false,
      "end": 99,
      "kind": "data",
      "start": 93
    },
    {
      "after_var": true,
      "end": 105,
      "kind": "data",
      "start": 104
    },
    {
      "after_var": false,
      "end": 161,
      "kind": "message",
      "start": 157
    },
    {
      "after_var": true,
      "end": 169,
      "kind": "message",
      "start": 166
    },
    {
      "after_var": false,
      "end": 200,
      "kind": "message",
      "start": 198
    },
    {
      "after_var": false,
      "end": 216,
      "kind": "message",
      "start": 213
    },
    {
      "after_var": false,
      "end": 250,
      "kind": "data",
      "start": 237
    },
    {
      "after_var": false,
      "end": 264,
      "kind": "message",
      "start": 260
    },
    {
      "after_var": false,
      "end": 271,
      "kind": "message",
      "start": 267
    },
    {
      "after_var": false,
      "end": 298,
      "kind": "data",
      "start": 290
    },
    {
      "after_var": false,
      "end": 329,
      "kind": "data",
      "start": 322
    },
    {
      "after_var": false,
      "end": 357,
      "kind": "data",
      "start": 337
    },
    {
      "after_var": false,
      "end": 367,
      "kind": "data",
      "start": 365
    },
    {
      "after_var": false,
      "end": 370,
      "kind": "data",
      "start": 369
    },
    {
      "after_var": false,
      "end": 373,
      "kind": "data",
      "start": 372
    },
    {
      "after_var": false,
      "end": 422,
      "kind": "data",
      "start": 396
    },
    {
      "after_var": true,
      "end": 431,
      "kind": "data",
      "start": 427
    },
    {
      "after_var": false,
      "end": 476,
      "kind": "data",
      "start": 452
    },
    {
      "after_var": false,
      "end": 504,
      "kind": "data",
      "start": 497
    },
    {
      "after_var": false,
      "end": 699,
      "kind": "data",
      "start": 685
    },
    {
      "after_var": false,
      "end": 936,
      "kind": "data",
      "start": 934
    },
    {
      "after_var": false,
      "end": 960,
      "kind": "data",
      "start": 955
    },
    {
      "after_var": false,
      "end": 995,
      "kind": "data",
      "start": 993
    },
    {
      "after_var": false,
      "end": 1009,
      "kind": "data",
      "start": 1004
    },
    {
      "after_var": false,
      "end": 1030,
      "kind": "data",
      "start": 1025
    },
    {
      "after_var": false,
      "end": 1049,
      "kind": "data",
      "start": 1046
    },
    {
      "after_var": false,
      "end": 1055,
      "kind": "data",
      "start": 1052
    },
    {
      "after_var": false,
      "end": 1106,
      "kind": "message",
      "start": 1095
    },
    {
      "after_var": false,
      "end": 1136,
      "kind": "data",
      "start": 1129
    },
    {
      "after_var": false,
      "end": 1168,
      "kind": "data",
      "start": 1162
    },
    {
      "after_var": false,
      "end": 1174,
      "kind": "data",
      "start": 1171
    },
    {
      "after_var": false,
      "end": 1199,
      "kind": "data",
      "start": 1197
    },
    {
      "after_var": true,
      "end": 1206,
      "kind": "data",
      "start": 1204
    }
  ],
  "jq_programs": [
    {
      "end": 533,
      "start": 513,
      "variables": []
    },
    {
      "end": 592,
      "start": 581,
      "variables": [
        "a",
        "n"
      ]
    },
    {
      "end": 630,
      "start": 628,
      "variables": []
    },
    {
      "end": 829,
      "start": 769,
      "variables": [
        "limit"
      ]
    }
  ],
  "lang": "bash"
}
```

## File: tests/golden/analysis/ftest.fish.json
```json
{
  "comments": [
    {
      "end": 790,
      "start": 742
    },
    {
      "end": 2888,
      "start": 2852
    },
    {
      "end": 4241,
      "start": 4191
    },
    {
      "end": 4901,
      "start": 4863
    },
    {
      "end": 5361,
      "start": 5342
    }
  ],
  "fragments": [],
  "jq_programs": [],
  "lang": "fish"
}
```

## File: tests/golden/analysis/jqdemo.sh.json
```json
{
  "comments": [
    {
      "end": 19,
      "start": 0
    },
    {
      "end": 74,
      "start": 20
    }
  ],
  "fragments": [
    {
      "after_var": false,
      "end": 229,
      "kind": "data",
      "start": 223
    },
    {
      "after_var": false,
      "end": 250,
      "kind": "message",
      "start": 243
    }
  ],
  "jq_programs": [
    {
      "end": 202,
      "start": 142,
      "variables": [
        "limit"
      ]
    }
  ],
  "lang": "bash"
}
```

## File: tests/golden/analysis/test_tiny.fish.json
```json
{
  "comments": [],
  "fragments": [],
  "jq_programs": [],
  "lang": "fish"
}
```

## File: tests/golden/analysis/tiny.fish.json
```json
{
  "comments": [],
  "fragments": [],
  "jq_programs": [],
  "lang": "fish"
}
```

## File: tests/golden/analysis/tiny.sh.json
```json
{
  "comments": [
    {
      "end": 19,
      "start": 0
    },
    {
      "end": 59,
      "start": 20
    }
  ],
  "fragments": [
    {
      "after_var": false,
      "end": 123,
      "kind": "message",
      "start": 104
    },
    {
      "after_var": false,
      "end": 190,
      "kind": "data",
      "start": 184
    },
    {
      "after_var": false,
      "end": 231,
      "kind": "data",
      "start": 225
    },
    {
      "after_var": false,
      "end": 250,
      "kind": "data",
      "start": 244
    }
  ],
  "jq_programs": [],
  "lang": "bash"
}
```

## File: tests/analysis_golden.rs
```rust
//! Python 版(mutate)の解析結果を正解として、同じ入力で同じ結果になるかを確かめる。
//!
//! 入力は `tests/fixtures/analysis/`、正解は `tests/golden/analysis/<入力のファイル名>.json`。
//! 正解は `tools/regen_golden.fish PATH/TO/mutate` で Python 版から作り直せる。
//! Rust で自然に書いた結果が Python 版と違ってよいときは、正解の方を作り直す(理由をコミットに書く)。

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use mutsh::lang::LangChoice;
use mutsh::{rules, syntax};
use serde_json::Value;

fn names(dir: &Path, suffix: &str) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .trim_end_matches(suffix)
                .to_string()
        })
        .collect()
}

#[test]
fn analysis_matches_the_python_version() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let (fixtures, golden) = (tests.join("fixtures/analysis"), tests.join("golden/analysis"));
    assert_eq!(
        names(&fixtures, ""),
        names(&golden, ".json"),
        "入力と正解が対応していません(regen_golden.fish)"
    );

    for name in names(&fixtures, "") {
        let path = fixtures.join(&name);
        let text = fs::read_to_string(&path).unwrap();
        let lang = LangChoice::Auto.pick(&path);
        let rules = rules::load(None, lang).unwrap();
        let got = syntax::dump_json(&text, lang.name(), &lang.analyze(&text, &rules).unwrap());
        let want: Value =
            serde_json::from_str(&fs::read_to_string(golden.join(format!("{name}.json"))).unwrap()).unwrap();
        assert_eq!(got, want, "{name}");
    }
}
```

## File: tools/compare_analysis.fish
```fish
#!/usr/bin/env fish
# 任意のファイルで、Python 版と Rust 版の解析結果を比べる。
#
# 使い方: tools/compare_analysis.fish MUTATE_DIR FILE...
#   MUTATE_DIR  Python 版のリポジトリ(tools/dump_analysis.py と pyproject.toml があるディレクトリ)
#               ~/.local/bin/mutate のような、インストール済みのコマンドではない
#   FILE...     比べたいファイル(カレントディレクトリからのパス)
#
# 終了コード: 0=全部同じ / 1=差がある / 2=使い方か環境の誤り(ファイルが無い、解析に失敗した、を含む)

if test (count $argv) -lt 2
    echo "usage: compare_analysis.fish MUTATE_DIR FILE..." >&2
    exit 2
end

set -l py (path resolve $argv[1])
if not test -f $py/tools/dump_analysis.py
    echo "error: $argv[1] は Python 版のリポジトリではありません(tools/dump_analysis.py がありません)" >&2
    echo "       git clone したディレクトリを渡してください。例: ~/src/mutate" >&2
    exit 2
end
set -l root (path resolve (status dirname)/..)

cargo build --quiet --example dump_analysis --manifest-path $root/Cargo.toml; or exit 2
set -l tmp (mktemp -d)
set -l diffs 0
set -l errors 0

for f in $argv[2..]
    if not test -f $f
        echo "MISSING  $f  (カレントディレクトリからのパスで指定してください)"
        set errors 1
        continue
    end

    uv run --quiet --project $py python $py/tools/dump_analysis.py $f >$tmp/py.json 2>$tmp/py.err
    set -l py_status $status
    $root/target/debug/examples/dump_analysis $f >$tmp/rs.json 2>$tmp/rs.err
    set -l rs_status $status

    if test $py_status -ne 0; or test $rs_status -ne 0
        # どちらかが失敗したら「同じ」とは言えない(両方失敗でも)
        echo "ERROR    $f"
        test $py_status -ne 0; and begin
            echo "  Python 版が失敗 (status $py_status):"
            sed 's/^/    /' $tmp/py.err
        end
        test $rs_status -ne 0; and begin
            echo "  Rust 版が失敗 (status $rs_status):"
            sed 's/^/    /' $tmp/rs.err
        end
        set errors 1
    else if cmp -s $tmp/py.json $tmp/rs.json
        echo "same     $f"
    else
        echo "DIFF     $f   (< Python / > Rust)"
        diff $tmp/py.json $tmp/rs.json
        set diffs 1
    end
end

rm -rf $tmp
test $errors -ne 0; and exit 2
exit $diffs
```

## File: tools/regen_golden.fish
```fish
#!/usr/bin/env fish
# Python 版(mutate)の解析結果を正解として tests/golden/analysis/ に書き出す。
#
# 使い方: tools/regen_golden.fish MUTATE_DIR
#   MUTATE_DIR  Python 版のリポジトリ(tools/dump_analysis.py と pyproject.toml があるディレクトリ)。uv が要る

if test (count $argv) -ne 1
    echo "usage: regen_golden.fish MUTATE_DIR" >&2
    exit 2
end
set -l py (path resolve $argv[1])
if not test -f $py/tools/dump_analysis.py
    echo "error: $argv[1] は Python 版のリポジトリではありません(tools/dump_analysis.py がありません)" >&2
    echo "       git clone したディレクトリを渡してください。例: ~/src/mutate" >&2
    exit 2
end
set -l root (path resolve (status dirname)/..)

for f in $root/tests/fixtures/analysis/*
    set -l out $root/tests/golden/analysis/(path basename $f).json
    uv run --quiet --project $py python $py/tools/dump_analysis.py $f >$out; or begin
        echo "error: $f の解析に失敗しました(Python 版)" >&2
        exit 1
    end
    echo "wrote $out"
end
```

## File: src/lang.rs
```rust
//! 言語(bash / fish)の選択。B 段階以降で、構文チェックのコマンドと解析(tree-sitter)もここに足す。

use std::path::Path;

use anyhow::Result;
use clap::ValueEnum;

use crate::rules::Rules;
use crate::syntax::{self, Analysis};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LangChoice {
    /// 対象の拡張子で決める(.fish なら fish、それ以外は bash)
    Auto,
    Bash,
    Fish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Bash,
    Fish,
}

impl LangChoice {
    pub fn pick(self, target: &Path) -> Lang {
        match self {
            LangChoice::Auto if target.extension().is_some_and(|e| e == "fish") => Lang::Fish,
            LangChoice::Auto | LangChoice::Bash => Lang::Bash,
            LangChoice::Fish => Lang::Fish,
        }
    }
}

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Lang::Bash => "bash",
            Lang::Fish => "fish",
        }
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
    fn explicit_choice_wins_over_the_extension() {
        assert_eq!(LangChoice::Bash.pick(Path::new("b.fish")), Lang::Bash);
        assert_eq!(LangChoice::Fish.pick(Path::new("b.sh")), Lang::Fish);
    }
}
```

## File: src/main.rs
```rust
use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};

use mutsh::cli::{Cli, Command, GenArgs};
use mutsh::rules;

/// 未実装のコマンドの終了コード(EX_SOFTWARE)。Python 版の 0 / 1 / 2 / 130 とは混ざらない値にしてある。
const NOT_IMPLEMENTED: u8 = 70;

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

/// B 段階: ここまでで確かめるのは、CLI と、ルールを読めることと、対象を解析できること。
/// mutant の生成は C 段階で足す。
fn load_and_analyze(target: &Path, args: &GenArgs) -> Result<()> {
    let lang = args.lang.pick(target);
    let rules = rules::load(args.rules.as_deref(), lang)?;
    eprintln!(
        "[A 段階] {} のルールを読みました: skip_line {} / replace {} / jq replace {}",
        lang.name(),
        rules.skip_line.len(),
        rules.replace.len(),
        rules.jq.replace.len()
    );
    let text = fs::read_to_string(target).with_context(|| format!("{} を読めません", target.display()))?;
    let info = lang.analyze(&text, &rules)?;
    eprintln!(
        "[B 段階] {} を解析しました: comment {} / 文字列 {} / jq プログラム {}",
        target.display(),
        info.comments.len(),
        info.fragments.len(),
        info.jq_programs.len()
    );
    Ok(())
}

fn run(cli: Cli) -> Result<ExitCode> {
    let name = match &cli.command {
        Command::Completion { shell } => {
            clap_complete::generate(*shell, &mut Cli::command(), "mutsh", &mut io::stdout());
            return Ok(ExitCode::SUCCESS);
        }
        Command::List(a) => {
            load_and_analyze(&a.target, &a.generate)?;
            "list"
        }
        Command::Run(a) => {
            load_and_analyze(&a.target, &a.generate)?;
            "run"
        }
        Command::Report(_) => "report",
        Command::Ignore(_) => "ignore",
    };
    eprintln!("mutsh {name}: まだ実装していません(C 段階以降)");
    Ok(ExitCode::from(NOT_IMPLEMENTED))
}
```

## File: tests/cli.rs
```rust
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
```

## File: Cargo.toml
```toml
[package]
name = "mutsh"
version = "0.1.0"
edition = "2024"
rust-version = "1.90"
description = "bash / fish スクリプト用ミューテーションテスト"
readme = "README.md"

[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
clap_complete = "4"
regex = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tree-sitter = "0.27"
tree-sitter-bash = "0.25"
tree-sitter-fish = "3"

[dev-dependencies]
tempfile = "3"
```

## File: README.md
```markdown
# mutsh

bash / fish スクリプト用のミューテーションテスト(Python 版 `mutate` の Rust 版)。

開発中。進み具合:

- [x] A: CLI(clap、`--version`、`completion`)、ルール JSON の読み込み
- [x] B: tree-sitter での解析(bash: コメント・文字列・jq / fish: コメント)
- [ ] C: 変異の生成
- [ ] D: 実行と判定(bats / ftest、タイムアウト、並列)
- [ ] E: 台帳・再開・出力
- [ ] F: テストの移植・e2e

## 開発

    cargo test
    cargo run --example dump_analysis -- FILE      # 解析結果を JSON で見る

Python 版との照合(正解は Python 版の出力。`tests/golden/analysis/`):

    tools/regen_golden.fish PATH/TO/mutate                  # 正解の作り直し(uv が要る)
    tools/compare_analysis.fish PATH/TO/mutate FILE...      # 任意のファイルで Python 版と比べる

Rust で自然に書いた結果が Python 版と違ってよいときは、正解の方を作り直す。
```
