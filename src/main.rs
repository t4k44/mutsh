use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{CommandFactory, Parser};
use indicatif::{ProgressBar, ProgressStyle};

use mutsh::cli::{Cli, Command, GenArgs, ListArgs, RESULTS, RunArgs};
use mutsh::exec::{self, Ctx, Exit, Workspace};
use mutsh::mutants::{self, JqMode, Mutant};
use mutsh::store::{self, Record, Status};
use mutsh::{backends::Runner, project, rules};

/// 未実装のコマンドの終了コード(EX_SOFTWARE)。Python 版の 0 / 1 / 2 / 130 とは混ざらない値にしてある。
const NOT_IMPLEMENTED: u8 = 70;
const INTERRUPTED: u8 = 130;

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
fn generate(target: &Path, root: &Path, args: &GenArgs) -> Result<(String, String, Vec<Mutant>)> {
    let rel = project::rel_path(root, target)?;
    let lang = args.lang.pick(target);
    let rules = rules::load(args.rules.as_deref(), lang)?;
    let text = fs::read_to_string(root.join(&rel)).with_context(|| format!("{rel} を読めません"))?;
    let ms = mutants::generate(&text, &rel, &rules, lang, &args.options()).with_context(|| rel.clone())?;
    Ok((rel, text, ms))
}

fn skipped(ms: &[Mutant]) -> usize {
    ms.iter().filter(|m| m.skip.is_some()).count()
}

/// `mutsh list | head` のように、読み手が先に閉じるのは失敗ではない。
fn finish_write(written: io::Result<()>) -> Result<ExitCode> {
    match written {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(ExitCode::SUCCESS),
    }
}

/// 1 mutant の1行表示(list と、run の生き残りで共通)。折り返さない。
fn mutant_line(line: usize, id: &str, op: &str, original: &str, mutated: &str) -> String {
    format!("{line:>4}  {id}  {op:<22} {original}  =>  {mutated}")
}

fn cmd_list(a: &ListArgs) -> Result<ExitCode> {
    let (_, _, ms) = generate(&a.target, &a.root, &a.generate)?;
    let mut out = BufWriter::new(io::stdout().lock());
    finish_write((|| {
        for m in &ms {
            let mark = if m.skip.is_some() { "  [skip]" } else { "" };
            writeln!(
                out,
                "{}{mark}",
                mutant_line(m.line, &m.id, &m.op, &m.original, &m.mutated)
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
    })())
}

/// 末尾の n 文字。
fn tail_chars(s: &str, n: usize) -> &str {
    let skip = s.chars().count().saturating_sub(n);
    s.char_indices().nth(skip).map_or("", |(i, _)| &s[i..])
}

fn cmd_run(a: &RunArgs) -> Result<ExitCode> {
    // 次の段階(E)で足す機能は、黙って無視せずに断る
    for (given, name) in [
        (a.rerun, "--rerun"),
        (a.lines.is_some(), "--lines"),
        (a.ledger.is_some(), "--ledger"),
        (a.slowest > 0, "--slowest"),
    ] {
        if given {
            bail!("{name} はまだ対応していません(E 段階)");
        }
    }
    let root = a
        .root
        .canonicalize()
        .with_context(|| format!("{} を読めません", a.root.display()))?;
    let rel_b = project::rel_path(&root, &a.tests)?;
    let results_path = a.results.clone().unwrap_or_else(|| root.join(RESULTS));
    let runner = Runner::pick(a.runner, &a.tests, &root);
    let use_abort = !a.no_abort && runner.supports_abort();
    if a.generate.jq == JqMode::Ops && exec::which("jq").is_none() {
        bail!("--jq ops には jq が必要です(変異後の jq の構文エラーを見分けるため)");
    }
    let (rel_t, text, all) = generate(&a.target, &root, &a.generate)?;
    let lang = a.generate.lang.pick(&a.target);

    // 振り分け: pragma(skip) / 今回回す。台帳(等価)と前回の結果の引き継ぎは E 段階
    let mut records: Vec<Record> = all
        .iter()
        .filter_map(|m| {
            m.skip
                .as_ref()
                .map(|reason| Record::new(m, Status::Skipped, 0.0, Some(reason.clone())))
        })
        .collect();
    let todo: Vec<Mutant> = all.into_iter().filter(|m| m.skip.is_none()).collect();

    // Ctrl-C: 実行中のテストを止めて、そこまでの結果を書いて終わる。2回目は即終了
    let cancel = Arc::new(AtomicBool::new(false));
    ctrlc::set_handler({
        let cancel = cancel.clone();
        move || {
            if cancel.swap(true, Ordering::SeqCst) {
                std::process::exit(i32::from(INTERRUPTED));
            }
        }
    })?;

    let t_start = Instant::now();
    let jobs = a.jobs.max(1);
    let ws = Workspace::new(&root, jobs)?;

    eprintln!("ベースライン(変更なし)を確認中...");
    let t0 = Instant::now();
    let base_timeout = if a.timeout > 0.0 { a.timeout } else { 120.0 };
    let base = exec::run_with(
        &runner.command(&rel_b, false, true),
        &ws.dirs[0],
        Duration::from_secs_f64(base_timeout),
        true,
        Some(&cancel),
    )?;
    let base_sec = t0.elapsed().as_secs_f64();
    if base.exit == Exit::Cancelled {
        return Ok(ExitCode::from(INTERRUPTED));
    }
    let Some(expect) = runner.baseline(base.exit.code(), &base.text) else {
        eprintln!("元のテストが通りません。先に {} を通してください", runner.name());
        if base.exit == Exit::Timeout {
            eprintln!("(ベースラインが {base_timeout:.0} 秒以内に終わりませんでした。--timeout で延ばせます)");
        }
        eprint!("{}", tail_chars(&base.text, 2000));
        return Ok(ExitCode::from(2));
    };
    let limit = if a.timeout > 0.0 {
        a.timeout
    } else {
        30f64.max(base_sec * 10.0)
    };
    eprintln!(
        "baseline {base_sec:.1}s / mutants {} 件を実行 (jobs={jobs}, timeout={limit:.0}s, abort={use_abort})",
        todo.len()
    );

    let bar = ProgressBar::new(todo.len() as u64);
    bar.set_style(ProgressStyle::with_template("{msg} {bar:30} {pos}/{len} {elapsed}").unwrap());
    let mut counts = [0usize; 4]; // killed, survived, unviable, timeout
    let ctx = Ctx {
        text: &text,
        target: &rel_t,
        tests: &rel_b,
        lang,
        runner: &runner,
        expect,
        timeout: Duration::from_secs_f64(limit),
        abort: use_abort,
    };
    let interrupted = exec::execute(&ctx, &ws.dirs, &todo, &cancel, |m, o| {
        let k = match o.status {
            Status::Killed => 0,
            Status::Survived => 1,
            Status::Unviable => 2,
            _ => 3,
        };
        counts[k] += 1;
        records.push(Record::new(m, o.status, o.secs, None));
        bar.set_message(format!(
            "k={} s={} u={} t={}",
            counts[0], counts[1], counts[2], counts[3]
        ));
        bar.inc(1);
    })?;
    bar.finish();
    drop(ws);

    let data = store::save_results(
        &results_path,
        store::Run {
            target: &rel_t,
            tests: &rel_b,
            records,
            duration_sec: t_start.elapsed().as_secs_f64(),
            baseline_sec: base_sec,
            slow_tests: runner.parse_timing(&base.text),
        },
    )?;

    // 簡易の表示。表の整形と --quickfix は、report コマンド(E 段階)で作る
    let s = &data.summary;
    let score = s.score.map_or("-".to_string(), |v| format!("{v}%"));
    println!(
        "killed {} / survived {} / unviable {} / timeout {} / skipped {}  (total {})  score {score}",
        s.killed, s.survived, s.unviable, s.timeout, s.skipped, s.total
    );
    let mut out = BufWriter::new(io::stdout().lock());
    let _ = (|| -> io::Result<()> {
        for r in data.mutants.iter().filter(|r| r.status == Status::Survived) {
            writeln!(
                out,
                "survived {}",
                mutant_line(r.line, &r.id, &r.op, &r.original, &r.mutated)
            )?;
        }
        out.flush()
    })();
    eprintln!("結果: {}", results_path.display());

    if interrupted {
        eprintln!("中断しました。ここまでの結果は書きました");
        return Ok(ExitCode::from(INTERRUPTED));
    }
    if a.fail_under.is_some_and(|min| s.score.is_none_or(|v| v < min)) {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

fn run(cli: Cli) -> Result<ExitCode> {
    let name = match &cli.command {
        Command::Completion { shell } => {
            clap_complete::generate(*shell, &mut Cli::command(), "mutsh", &mut io::stdout());
            return Ok(ExitCode::SUCCESS);
        }
        Command::List(a) => return cmd_list(a),
        Command::Run(a) => return cmd_run(a),
        Command::Report(_) => "report",
        Command::Ignore(_) => "ignore",
    };
    eprintln!("mutsh {name}: まだ実装していません(E 段階)");
    Ok(ExitCode::from(NOT_IMPLEMENTED))
}
