// A 段階: ルールのフィールドと RESULTS / LEDGER は、B 段階以降で使う。使い始めたらこの行を消す。
#![allow(dead_code)]

mod cli;
mod lang;
mod rules;

use std::io;
use std::process::ExitCode;

use anyhow::Result;
use clap::{CommandFactory, Parser};

use cli::{Cli, Command, GenArgs};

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

/// A 段階: ここまでで確かめるのは、CLI と、ルールを読めること。mutant の生成は B・C 段階で足す。
fn load_and_report(target: &std::path::Path, args: &GenArgs) -> Result<()> {
    let lang = args.lang.pick(target);
    let rules = rules::load(args.rules.as_deref(), lang)?;
    eprintln!(
        "[A 段階] {} のルールを読みました: skip_line {} / replace {} / jq replace {}",
        lang.name(),
        rules.skip_line.len(),
        rules.replace.len(),
        rules.jq.replace.len()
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
            load_and_report(&a.target, &a.generate)?;
            "list"
        }
        Command::Run(a) => {
            load_and_report(&a.target, &a.generate)?;
            "run"
        }
        Command::Report(_) => "report",
        Command::Ignore(_) => "ignore",
    };
    eprintln!("mutsh {name}: まだ実装していません(B 段階以降)");
    Ok(ExitCode::from(NOT_IMPLEMENTED))
}
