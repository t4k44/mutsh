use std::fs;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{CommandFactory, Parser};
use indicatif::{ProgressBar, ProgressStyle};

use mutsh::cli::{Cli, Command, GenArgs, IgnoreArgs, LEDGER, ListArgs, RESULTS, ReportArgs, RunArgs};
use mutsh::exec::{self, Ctx, Exit, Workspace};
use mutsh::lang::Picked;
use mutsh::mutants::{self, JqMode, Mutant};
use mutsh::store::{self, LedgerEntry, Status};
use mutsh::{backends::Runner, plan, project, report, rules};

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

/// 対象から作った mutant と、読んだ内容・言語の判定。
struct Generated {
    /// root からの相対パス(mutant の ID に入る名前)
    rel: String,
    text: String,
    mutants: Vec<Mutant>,
    picked: Picked,
}

/// 対象を root からの相対パスにして読み、言語を決めて、mutant を作る。
/// 言語は `--lang` > 拡張子 > シバン(1 行目)> bash の順で決める。対応していないシバンは警告する。
fn generate(target: &Path, root: &Path, args: &GenArgs) -> Result<Generated> {
    let rel = project::rel_path(root, target)?;
    let text = fs::read_to_string(root.join(&rel)).with_context(|| format!("{rel} を読めません"))?;
    let picked = args.lang.detect(target, text.lines().next().unwrap_or(""));
    if let Some(w) = &picked.warning {
        eprintln!("警告: {w}");
    }
    let rules = rules::load(args.rules.as_deref(), picked.lang)?;
    let mutants = mutants::generate(&text, &rel, &rules, picked.lang, &args.options()).with_context(|| rel.clone())?;
    Ok(Generated {
        rel,
        text,
        mutants,
        picked,
    })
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
    let ms = generate(&a.target, &a.root, &a.generate)?.mutants;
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

fn use_color() -> bool {
    io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

/// 標準出力に書く。`mutsh report | head` のように読み手が先に閉じても、失敗にしない。
fn print_stdout(text: &str) {
    let _ = io::stdout().lock().write_all(text.as_bytes());
}

fn cmd_report(a: &ReportArgs) -> Result<ExitCode> {
    let file = a.file.clone().unwrap_or_else(|| a.root.join(RESULTS));
    let Some(data) = store::load_results(&file)? else {
        eprintln!("{} がありません", file.display());
        return Ok(ExitCode::from(2));
    };
    if a.quickfix {
        print_stdout(
            &report::quickfix_lines(&data)
                .iter()
                .map(|l| format!("{l}\n"))
                .collect::<String>(),
        );
    } else {
        print_stdout(&report::render(&data, a.slowest, use_color()));
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_ignore(a: &IgnoreArgs) -> Result<ExitCode> {
    let results = a.results.clone().unwrap_or_else(|| a.root.join(RESULTS));
    let ledger = a.ledger.clone().unwrap_or_else(|| a.root.join(LEDGER));
    let data = store::load_results(&results)?;
    let Some((data, m)) = data
        .as_ref()
        .and_then(|d| Some((d, d.mutants.iter().find(|m| m.id == a.mutant_id)?)))
    else {
        eprintln!("{} が {} にありません", a.mutant_id, results.display());
        return Ok(ExitCode::from(2));
    };
    store::add_to_ledger(
        &ledger,
        LedgerEntry {
            id: m.id.clone(),
            target: data.target.clone(),
            line: m.line,
            op: m.op.clone(),
            original: m.original.clone(),
            mutated: m.mutated.clone(),
            reason: a.reason.clone(),
        },
    )?;
    println!("{} に追加しました: {}  =>  {}", ledger.display(), m.original, m.mutated);
    Ok(ExitCode::SUCCESS)
}

fn cmd_run(a: &RunArgs) -> Result<ExitCode> {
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
    let Generated {
        rel: rel_t,
        text,
        mutants: all,
        picked,
    } = generate(&a.target, &root, &a.generate)?;
    let lang = picked.lang;

    // 振り分け: 台帳(等価)/ pragma(skip)/ 前回の結果から引き継ぐ / 今回回す
    let ledger_path = a.ledger.clone().unwrap_or_else(|| root.join(LEDGER));
    let ledger = store::load_ledger(&ledger_path)?;
    let prev = if a.rerun || a.lines.is_some() {
        store::load_results(&results_path)?
    } else {
        None
    };
    let plan::Plan {
        mut records,
        todo,
        carried,
        stale,
    } = plan::plan(&all, &ledger, prev.as_ref(), a.rerun, a.lines);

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

    // 元の対象が構文チェックを通らないと、全 mutant が unviable になり、何も確かめられない
    // (言語の取り違えなど)。時間のかかるベースラインの前に止める
    let syntax = exec::check_target_syntax(lang, &root, &rel_t, Some(&cancel))?;
    match syntax.exit {
        Exit::Cancelled => return Ok(ExitCode::from(INTERRUPTED)),
        Exit::Code(0) => {}
        exit => {
            eprintln!(
                "対象 {rel_t} が、{} の構文チェックを通りません: {}",
                lang.name(),
                lang.syntax_cmd(&rel_t).join(" ")
            );
            if exit == Exit::Timeout {
                eprintln!("(構文チェックが終わりませんでした)");
            }
            let tail = tail_chars(&syntax.text, 2000).trim_end();
            if !tail.is_empty() {
                eprintln!("{tail}");
            }
            eprintln!(
                "言語の判定が違うか、対象に構文エラーがあります(言語の判定: {})。--lang bash|fish で指定できます",
                picked.basis.describe()
            );
            return Ok(ExitCode::from(2));
        }
    }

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
        "baseline {base_sec:.1}s / mutants {} 件を実行 (lang={}, jobs={jobs}, timeout={limit:.0}s, abort={use_abort}, 引き継ぎ {carried} 件, stale {stale} 件)",
        todo.len(),
        lang.name()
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
        records.push(store::Record::new(m, o.status, o.secs, None));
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

    print_stdout(&report::render(&data, a.slowest, use_color()));
    let s = &data.summary;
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
    match &cli.command {
        Command::Completion { shell } => {
            clap_complete::generate(*shell, &mut Cli::command(), "mutsh", &mut io::stdout());
            Ok(ExitCode::SUCCESS)
        }
        Command::List(a) => cmd_list(a),
        Command::Run(a) => cmd_run(a),
        Command::Report(a) => cmd_report(a),
        Command::Ignore(a) => cmd_ignore(a),
    }
}
