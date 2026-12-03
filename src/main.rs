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
