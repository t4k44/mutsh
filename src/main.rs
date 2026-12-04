use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};

use mutsh::cli::{Cli, Command, GenArgs, ListArgs};
use mutsh::mutants::{self, Mutant};
use mutsh::{project, rules};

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

/// 対象を root からの相対パスにして読み、mutant を作る。mutant の ID に入る名前は、その相対パス。
fn generate(target: &Path, root: &Path, args: &GenArgs) -> Result<(String, Vec<Mutant>)> {
    let rel = project::rel_path(root, target)?;
    let lang = args.lang.pick(target);
    let rules = rules::load(args.rules.as_deref(), lang)?;
    let text = fs::read_to_string(root.join(&rel)).with_context(|| format!("{rel} を読めません"))?;
    let ms = mutants::generate(&text, &rel, &rules, lang, &args.options()).with_context(|| rel.clone())?;
    Ok((rel, ms))
}

fn skipped(ms: &[Mutant]) -> usize {
    ms.iter().filter(|m| m.skip.is_some()).count()
}

fn cmd_list(a: &ListArgs) -> Result<ExitCode> {
    let (_, ms) = generate(&a.target, &a.root, &a.generate)?;
    let mut out = BufWriter::new(io::stdout().lock());
    let written = (|| -> io::Result<()> {
        for m in &ms {
            let mark = if m.skip.is_some() { "  [skip]" } else { "" };
            // 折り返さない
            writeln!(
                out,
                "{:>4}  {}  {:<22} {}  =>  {}{mark}",
                m.line, m.id, m.op, m.original, m.mutated
            )?;
        }
        let n = skipped(&ms);
        let tail = if n > 0 {
            format!(" (うち skip {n})")
        } else {
            String::new()
        };
        writeln!(out, "{} mutants{tail}", ms.len())?;
        out.flush()
    })();
    match written {
        // `mutsh list | head` のように、読み手が先に閉じるのは失敗ではない
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(ExitCode::SUCCESS),
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let name = match &cli.command {
        Command::Completion { shell } => {
            clap_complete::generate(*shell, &mut Cli::command(), "mutsh", &mut io::stdout());
            return Ok(ExitCode::SUCCESS);
        }
        Command::List(a) => return cmd_list(a),
        Command::Run(a) => {
            // C 段階: ここまでで確かめるのは、mutant を作れること。実行と判定は D 段階で足す。
            let (rel, ms) = generate(&a.target, &a.root, &a.generate)?;
            eprintln!("[C 段階] {rel}: mutant {} 件(うち skip {})", ms.len(), skipped(&ms));
            "run"
        }
        Command::Report(_) => "report",
        Command::Ignore(_) => "ignore",
    };
    eprintln!("mutsh {name}: まだ実装していません(D 段階以降)");
    Ok(ExitCode::from(NOT_IMPLEMENTED))
}
