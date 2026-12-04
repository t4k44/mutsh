//! mutant の生成結果を JSON で出す。Python 版の `tools/dump_mutants.py` と同じ形。
//!
//!     cargo run --example dump_mutants -- FILE [--target NAME] [--lang auto|bash|fish] [--rules PATH]
//!         [--first-only] [--no-pragma] [--strings none|data|all] [--jq skip|ops] [--all-combos]

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use mutsh::lang::LangChoice;
use mutsh::mutants::{self, GenOptions, JqMode, Strings};
use mutsh::rules;
use serde_json::{Map, Value};

#[derive(Parser)]
struct Args {
    file: PathBuf,
    /// mutant の ID に入る名前(既定は FILE のファイル名)
    #[arg(long)]
    target: Option<String>,
    #[arg(long, value_enum, default_value_t = LangChoice::Auto)]
    lang: LangChoice,
    #[arg(long)]
    rules: Option<PathBuf>,
    #[arg(long)]
    first_only: bool,
    #[arg(long)]
    no_pragma: bool,
    #[arg(long, value_enum, default_value_t = Strings::None)]
    strings: Strings,
    #[arg(long, value_enum, default_value_t = JqMode::Skip)]
    jq: JqMode,
    /// 標準の組み合わせをまとめて出す(正解データ用)
    #[arg(long)]
    all_combos: bool,
}

fn main() -> Result<()> {
    let a = Args::parse();
    let text = fs::read_to_string(&a.file).with_context(|| format!("{} を読めません", a.file.display()))?;
    let lang = a.lang.pick(&a.file);
    let rules = rules::load(a.rules.as_deref(), lang)?;
    let target = a
        .target
        .unwrap_or_else(|| a.file.file_name().unwrap_or_default().to_string_lossy().into_owned());
    let run =
        |opts: &GenOptions| mutants::dump_json(&text, lang, mutants::generate(&text, &target, &rules, lang, opts));

    let out = if a.all_combos {
        let mut m = Map::new();
        for (name, opts) in mutants::combos() {
            m.insert(name.to_string(), run(&opts)?);
        }
        Value::Object(m)
    } else {
        run(&GenOptions {
            first_only: a.first_only,
            pragma: !a.no_pragma,
            strings: a.strings,
            jq: a.jq,
        })?
    };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
