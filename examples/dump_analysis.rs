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
