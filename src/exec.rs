//! 子プロセスの実行、作業ディレクトリの複製、mutant の並列実行。
//!
//! 子プロセスは新しいプロセスグループで動かし、タイムアウトや中断のときは孫プロセスごと止める。

use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};

use crate::backends::{Expect, Runner};
use crate::lang::Lang;
use crate::mutants::Mutant;
use crate::store::{Status, round_to};

/// 複製しないもの(どの階層でも、名前で判定)。
pub const IGNORE: &[&str] = &[
    ".git",
    ".jj",
    "mutants",
    ".venv",
    "node_modules",
    "__pycache__",
    "mutate-results.json",
];

/// 構文チェック(bash -n / fish --no-execute)の上限。コードは実行しないので、これで足りる。
const SYNTAX_CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// jq のコンパイルチェックの上限。
const JQ_CHECK_TIMEOUT: Duration = Duration::from_secs(10);

// ---- 子プロセス

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// 終了コード。シグナルで死んだときは、シグナル番号の負の値
    Code(i32),
    Timeout,
    /// 中断された(Ctrl-C)
    Cancelled,
}

impl Exit {
    pub fn code(self) -> Option<i32> {
        match self {
            Exit::Code(c) => Some(c),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Output {
    pub exit: Exit,
    /// capture したときの、stdout と stderr を混ぜた出力。timeout・中断のときは空
    pub text: String,
}

enum Event {
    Exited(ExitStatus),
    Output(Vec<u8>),
}

fn kill_group(pid: u32) {
    // SAFETY: 負の pid はプロセスグループへの送信。失敗(既に無い)は無視してよい
    unsafe { libc::kill(-(pid as i32), libc::SIGKILL) };
}

fn exit_of(s: ExitStatus) -> Exit {
    Exit::Code(s.code().or_else(|| s.signal().map(|n| -n)).unwrap_or(-1))
}

/// 実行して、終了コードと出力を返す。`timeout` を過ぎるか `cancel` が立てば、孫プロセスごと止める。
/// `capture` が false なら出力は捨てる。起動できない(コマンドが無いなど)ときだけ Err。
pub fn run_with(
    cmd: &[String],
    cwd: &Path,
    timeout: Duration,
    capture: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Output> {
    let mut command = Command::new(&cmd[0]);
    command
        .args(&cmd[1..])
        .current_dir(cwd)
        .process_group(0)
        .stdin(Stdio::null());
    let reader = if capture {
        let (r, w) = io::pipe()?;
        command.stdout(w.try_clone()?).stderr(w); // 出力は1本に混ぜる
        Some(r)
    } else {
        command.stdout(Stdio::null()).stderr(Stdio::null());
        None
    };
    let mut child = command
        .spawn()
        .with_context(|| format!("{} を起動できません", cmd[0]))?;
    drop(command); // 書き込み側を手放さないと、読み手が EOF を見られない
    let pid = child.id();

    let (tx, rx) = mpsc::channel();
    let waiter_tx = tx.clone();
    thread::spawn(move || {
        if let Ok(status) = child.wait() {
            let _ = waiter_tx.send(Event::Exited(status));
        }
    });
    let mut output = if let Some(mut r) = reader {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = r.read_to_end(&mut buf);
            let _ = tx.send(Event::Output(buf));
        });
        None
    } else {
        Some(Vec::new())
    };

    let deadline = Instant::now() + timeout;
    let mut status = None;
    let stopped = loop {
        if let (Some(s), Some(_)) = (status, &output) {
            break Ok(s);
        }
        let wait = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(100));
        match rx.recv_timeout(wait) {
            Ok(Event::Exited(s)) => status = Some(s),
            Ok(Event::Output(b)) => output = Some(b),
            Err(_) if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) => break Err(Exit::Cancelled),
            Err(_) if Instant::now() >= deadline => break Err(Exit::Timeout),
            Err(_) => {}
        }
    };
    match stopped {
        Ok(s) => Ok(Output {
            exit: exit_of(s),
            text: String::from_utf8_lossy(&output.unwrap_or_default()).into_owned(),
        }),
        Err(exit) => {
            kill_group(pid);
            if status.is_none() {
                // 回収を待つ(SIGKILL なのですぐ。固まったプロセスのために、待つのは短く打ち切る)
                let until = Instant::now() + Duration::from_secs(5);
                while let Ok(ev) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    if matches!(ev, Event::Exited(_)) {
                        break;
                    }
                }
            }
            Ok(Output {
                exit,
                text: String::new(),
            })
        }
    }
}

pub fn run(cmd: &[String], cwd: &Path, timeout: Duration, capture: bool) -> Result<Output> {
    run_with(cmd, cwd, timeout, capture, None)
}

/// jq のプログラムがコンパイルできるか。jq は構文エラーで終了コード 3、実行時エラーは 5 を返す。
///
/// `bash -n` は jq の中身を見ないので、これがないと jq の構文エラーが「テストで検出できた」ことになる。
/// プログラムが参照する変数は、ダミー値(null)で渡す(渡さないと未定義の変数も終了コード 3 になる)。
pub fn jq_compile_ok(program: &str, variables: &[String], cancel: Option<&AtomicBool>) -> Result<bool> {
    let mut cmd: Vec<String> = vec!["jq".into(), "-n".into()];
    for v in variables {
        cmd.extend(["--argjson".into(), v.clone(), "null".into()]);
    }
    cmd.push(program.into());
    let out = run_with(&cmd, Path::new("."), JQ_CHECK_TIMEOUT, false, cancel)?;
    Ok(out.exit != Exit::Code(3)) // タイムアウトと中断は「コンパイルできた」扱い
}

/// PATH から実行ファイルを探す。
pub fn which(name: &str) -> Option<PathBuf> {
    which_in(name, &std::env::var_os("PATH")?)
}

/// `which` の本体。探す場所(PATH の形式)を渡せる(テスト用)。
fn which_in(name: &str, paths: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(paths)
        .map(|d| d.join(name))
        .find(|c| fs::metadata(c).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

// ---- 作業ディレクトリ

fn copy_tree(src: &Path, dst: &Path, skip: &Path) -> io::Result<()> {
    fs::create_dir(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        let from = entry.path();
        if IGNORE.iter().any(|i| name == *i) || from == skip {
            continue;
        }
        let to = dst.join(&name);
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            symlink(fs::read_link(&from)?, &to)?;
        } else if ft.is_dir() {
            copy_tree(&from, &to, skip)?;
        } else if ft.is_file() {
            fs::copy(&from, &to)?; // 実行権限も引き継ぐ
        } // FIFO やソケットは複製しない(読むと固まる)
    }
    fs::set_permissions(dst, fs::metadata(src)?.permissions())
}

/// プロジェクトの複製を、並列数だけ用意する。mutant は、ワーカーごとに自分の複製の中で試す。
pub struct Workspace {
    base: tempfile::TempDir,
    pub dirs: Vec<PathBuf>,
}

impl Workspace {
    pub fn new(root: &Path, jobs: usize) -> Result<Self> {
        let base = tempfile::Builder::new().prefix("mutsh-").tempdir()?;
        let dirs: Vec<PathBuf> = (0..jobs.max(1)).map(|k| base.path().join(format!("w{k}"))).collect();
        // root の中に一時ディレクトリがあっても、自分自身を複製しない
        let skip = base.path().to_path_buf();
        thread::scope(|s| {
            let handles: Vec<_> = dirs
                .iter()
                .map(|d| {
                    s.spawn(|| {
                        copy_tree(root, d, &skip).with_context(|| format!("{} を複製できません", root.display()))
                    })
                })
                .collect();
            handles
                .into_iter()
                .try_for_each(|h| h.join().map_err(|_| anyhow!("複製のスレッドが落ちました"))?)
        })?;
        Ok(Workspace { base, dirs })
    }

    pub fn base(&self) -> &Path {
        self.base.path()
    }
}

// ---- mutant の実行

/// 1つの mutant の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub status: Status,
    pub secs: f64,
}

/// 全 mutant に共通の条件。
pub struct Ctx<'a> {
    /// 対象の元のテキスト(mutant はこれに適用する)
    pub text: &'a str,
    /// root からの、対象とテストの相対パス
    pub target: &'a str,
    pub tests: &'a str,
    pub lang: Lang,
    pub runner: &'a Runner,
    pub expect: Expect,
    pub timeout: Duration,
    pub abort: bool,
}

/// 対象のファイルを書き換える。リンクならリンクを外して、通常のファイルとして書く(元のファイルを触らない)。
fn write_target(path: &Path, content: &str) -> io::Result<()> {
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        let perms = fs::metadata(path)?.permissions();
        fs::remove_file(path)?;
        fs::write(path, content)?;
        return fs::set_permissions(path, perms);
    }
    fs::write(path, content) // 既存のファイルへの上書きなので、実行権限は保たれる
}

/// 元の対象(変異なし)が、構文チェックを通るか確かめる。`dir` は root、`target` はそこからの相対パス。
/// 通らないなら、全 mutant が unviable になって何も確かめられない(言語の取り違えなど)。
/// `run` は、時間のかかるベースラインの前に、これで止める。
pub fn check_target_syntax(lang: Lang, dir: &Path, target: &str, cancel: Option<&AtomicBool>) -> Result<Output> {
    run_with(&lang.syntax_cmd(target), dir, SYNTAX_CHECK_TIMEOUT, true, cancel)
}

/// `dir` の中の対象を mutant に書き換えて、構文チェック → (jq なら)jq のコンパイル → テスト、の順に試す。
/// 中断されたら None。
pub fn run_mutant(ctx: &Ctx, m: &Mutant, dir: &Path, cancel: &AtomicBool) -> Result<Option<Outcome>> {
    let path = dir.join(ctx.target);
    let mutated = m.apply(ctx.text);
    write_target(&path, &mutated).with_context(|| format!("{} に書けません", path.display()))?;
    let t0 = Instant::now();
    let done = |status| {
        Ok(Some(Outcome {
            status,
            secs: round_to(t0.elapsed().as_secs_f64(), 3),
        }))
    };

    let syntax = run_with(
        &ctx.lang.syntax_cmd(&path.to_string_lossy()),
        dir,
        SYNTAX_CHECK_TIMEOUT,
        false,
        Some(cancel),
    )?;
    match syntax.exit {
        Exit::Cancelled => return Ok(None),
        Exit::Code(0) => {}
        _ => return done(Status::Unviable),
    }
    if let Some(p) = &m.jq {
        let end = (p.end + m.repl.len()).saturating_sub(m.end - m.start); // 変異で伸び縮みした分
        if !jq_compile_ok(&mutated[p.start..end], &p.variables, Some(cancel))? {
            return done(Status::Unviable);
        }
    }
    let cmd = ctx.runner.command(ctx.tests, ctx.abort, false);
    let out = run_with(&cmd, dir, ctx.timeout, ctx.runner.capture_mutant(), Some(cancel))?;
    match out.exit {
        Exit::Cancelled => Ok(None),
        // 止まらなかった = テストが検出した、として数える
        Exit::Timeout => done(Status::Timeout),
        Exit::Code(c) if ctx.runner.survived(c, &out.text, ctx.expect) => done(Status::Survived),
        Exit::Code(_) => done(Status::Killed),
    }
}

/// mutant を並列に実行し、終わるたびに `on_result` を呼ぶ(呼ぶのは呼び出し元のスレッド)。
/// `cancel` が立つと、実行中の子プロセスを止めて、未実行の分は捨てて戻る。戻り値は「中断したか」。
pub fn execute(
    ctx: &Ctx,
    dirs: &[PathBuf],
    todo: &[Mutant],
    cancel: &AtomicBool,
    mut on_result: impl FnMut(&Mutant, Outcome),
) -> Result<bool> {
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel::<(usize, Result<Option<Outcome>>)>();
    let mut failure = None;
    thread::scope(|s| {
        for dir in dirs {
            let (tx, next) = (tx.clone(), &next);
            s.spawn(move || {
                while !cancel.load(Ordering::SeqCst) {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(m) = todo.get(i) else { break };
                    if tx.send((i, run_mutant(ctx, m, dir, cancel))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        for (i, result) in rx {
            match result {
                Ok(Some(outcome)) => on_result(&todo[i], outcome),
                Ok(None) => {}
                Err(e) => {
                    failure.get_or_insert(e);
                    cancel.store(true, Ordering::SeqCst); // 続けても意味がないので、全部止める
                }
            }
        }
    });
    match failure {
        Some(e) => Err(e),
        None => Ok(cancel.load(Ordering::SeqCst)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn sh(script: &str) -> Vec<String> {
        ["sh", "-c", script].map(String::from).into()
    }

    fn secs(n: f64) -> Duration {
        Duration::from_secs_f64(n)
    }

    /// プロセスが生きているか。ゾンビ(終わっていて、回収されていないだけ)は死んだ扱い。
    fn alive(pid: i32) -> bool {
        match fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(s) => s
                .rsplit_once(')')
                .is_some_and(|(_, rest)| !rest.trim_start().starts_with('Z')),
            Err(_) => unsafe { libc::kill(pid, 0) == 0 },
        }
    }

    fn read_pid(path: &Path) -> i32 {
        for _ in 0..100 {
            if let Ok(s) = fs::read_to_string(path)
                && let Ok(n) = s.trim().parse()
            {
                return n;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("{} に pid が書かれません", path.display());
    }

    // ---- run

    #[test]
    fn which_finds_executables_on_the_path_only() {
        assert!(which("sh").is_some());
        assert!(which("no-such-command-xyz").is_none());
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("plain"), "").unwrap(); // 実行権限がない
        assert!(std::env::split_paths(&std::env::var_os("PATH").unwrap()).all(|d| d != dir.path()));
    }

    #[test]
    fn which_in_needs_a_regular_file_with_an_execute_bit() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        let make = |name: &str, mode: u32| {
            let f = p.join(name);
            fs::write(&f, "").unwrap();
            fs::set_permissions(&f, fs::Permissions::from_mode(mode)).unwrap();
        };
        make("exe", 0o755);
        make("plain", 0o644); // 実行権限がない
        fs::create_dir(p.join("adir")).unwrap(); // ディレクトリは、実行ビットがあっても対象外
        let paths = std::env::join_paths([p]).unwrap();
        assert_eq!(which_in("exe", &paths), Some(p.join("exe")));
        assert_eq!(which_in("plain", &paths), None);
        assert_eq!(which_in("adir", &paths), None);
        assert_eq!(which_in("none", &paths), None);
    }

    #[test]
    fn run_reports_the_exit_code_and_merges_stderr_into_stdout() {
        let o = run(&sh("echo out; echo err >&2; exit 3"), Path::new("."), secs(10.0), true).unwrap();
        assert_eq!(o.exit, Exit::Code(3));
        assert!(o.text.contains("out") && o.text.contains("err"), "{:?}", o.text);
        assert_eq!(o.exit.code(), Some(3));
    }

    #[test]
    fn run_without_capture_discards_output() {
        let o = run(&sh("echo out; echo err >&2"), Path::new("."), secs(10.0), false).unwrap();
        assert_eq!((o.exit, o.text.as_str()), (Exit::Code(0), ""));
    }

    #[test]
    fn run_uses_the_given_directory_and_a_closed_stdin() {
        let dir = tempfile::tempdir().unwrap();
        let o = run(&sh("pwd; cat"), dir.path(), secs(10.0), true).unwrap(); // cat は stdin を読む。すぐ EOF
        assert_eq!(o.exit, Exit::Code(0));
        assert_eq!(o.text.trim(), dir.path().canonicalize().unwrap().to_str().unwrap());
    }

    #[test]
    fn run_signal_death_is_a_negative_code_and_invalid_utf8_is_replaced() {
        assert_eq!(
            run(&sh("kill -9 $$"), Path::new("."), secs(10.0), true).unwrap().exit,
            Exit::Code(-9)
        );
        let o = run(&sh(r"printf 'a\377b'"), Path::new("."), secs(10.0), true).unwrap();
        assert_eq!(o.text, "a\u{fffd}b");
    }

    #[test]
    fn run_a_missing_command_is_an_error_that_names_it() {
        let e = run(&["no-such-command-xyz".into()], Path::new("."), secs(1.0), false).unwrap_err();
        assert!(format!("{e:#}").contains("no-such-command-xyz"), "{e:#}");
    }

    #[test]
    fn run_timeout_kills_the_whole_process_group_quickly() {
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("pid");
        let script = format!("sleep 60 & echo $! > {}; wait", pidfile.display());
        let t0 = Instant::now();
        let o = run(&sh(&script), Path::new("."), secs(0.5), true).unwrap();
        assert_eq!((o.exit, o.text.as_str()), (Exit::Timeout, ""));
        assert!(t0.elapsed() < secs(5.0), "{:?}", t0.elapsed());
        let grandchild = read_pid(&pidfile);
        thread::sleep(Duration::from_millis(100));
        assert!(!alive(grandchild), "孫プロセスが残っています");
    }

    #[test]
    fn run_times_out_when_a_background_process_keeps_the_output_open() {
        // 親は終わるが、孫が出力を開いたまま残る: 出力が閉じないので、タイムアウトとして止める
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("pid");
        let script = format!("sleep 60 & echo $! > {}; exit 0", pidfile.display());
        let o = run(&sh(&script), Path::new("."), secs(0.5), true).unwrap();
        assert_eq!(o.exit, Exit::Timeout);
        thread::sleep(Duration::from_millis(100));
        assert!(!alive(read_pid(&pidfile)));
        // 出力を捨てるなら、孫が残っても親が終われば終わり(孫は残る。後始末は呼び出し側の複製ごと)
        let o = run(&sh("sleep 1 & exit 0"), Path::new("."), secs(10.0), false).unwrap();
        assert_eq!(o.exit, Exit::Code(0));
    }

    #[test]
    fn run_cancel_stops_the_child_promptly() {
        let cancel = AtomicBool::new(false);
        let t0 = Instant::now();
        let o = thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(200));
                cancel.store(true, Ordering::SeqCst);
            });
            run_with(&sh("sleep 60"), Path::new("."), secs(120.0), true, Some(&cancel)).unwrap()
        });
        assert_eq!(o.exit, Exit::Cancelled);
        assert!(t0.elapsed() < secs(5.0), "{:?}", t0.elapsed());
    }

    #[test]
    fn jq_compile_check_separates_syntax_errors_from_runtime_errors() {
        if Command::new("jq").arg("--version").output().is_err() {
            eprintln!("skip: jq がありません");
            return;
        }
        assert!(jq_compile_ok(".a + 1", &[], None).unwrap());
        assert!(!jq_compile_ok(".a +", &[], None).unwrap()); // 終了コード 3
        assert!(jq_compile_ok("error(\"x\")", &[], None).unwrap()); // 実行時エラー(5)は、コンパイルできている
        assert!(!jq_compile_ok(".a + $v", &[], None).unwrap()); // 変数を渡さないと未定義(3)
        assert!(jq_compile_ok(".a + $v", &["v".to_string()], None).unwrap());
    }

    // ---- Workspace

    #[test]
    fn workspace_copies_the_project_without_ignored_entries_and_keeps_symlinks_and_modes() {
        let src = tempfile::tempdir().unwrap();
        let r = src.path();
        for d in [".git", "node_modules/x", "sub/.git", "sub/__pycache__", "tests"] {
            fs::create_dir_all(r.join(d)).unwrap();
            fs::write(r.join(d).join("f.txt"), "x").unwrap();
        }
        fs::write(r.join("sub/keep.txt"), "x").unwrap();
        fs::write(r.join("tiny.sh"), "echo\n").unwrap();
        fs::set_permissions(r.join("tiny.sh"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(r.join("tests/mutate-results.json"), "{}").unwrap(); // 名前で除く(tests/ の中でも)
        fs::write(r.join("tests/.mutate-ignore.json"), "{}").unwrap(); // 台帳は複製に含める
        fs::write(r.join("tests/t.bats"), "x").unwrap();
        symlink("tiny.sh", r.join("link")).unwrap();
        symlink("/nonexistent/target", r.join("dangling")).unwrap(); // 壊れたリンクも、そのまま
        Command::new("mkfifo").arg(r.join("fifo")).status().unwrap();

        let ws = Workspace::new(r, 2).unwrap();
        assert_eq!(ws.dirs.len(), 2);
        for d in &ws.dirs {
            let mut names: Vec<_> = fs::read_dir(d)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            assert_eq!(
                names,
                ["dangling", "link", "sub", "tests", "tiny.sh"],
                "{}",
                d.display()
            ); // fifo は複製しない
            assert_eq!(fs::read_link(d.join("link")).unwrap(), Path::new("tiny.sh"));
            assert_eq!(
                fs::read_link(d.join("dangling")).unwrap(),
                Path::new("/nonexistent/target")
            );
            assert_eq!(
                fs::metadata(d.join("tiny.sh")).unwrap().permissions().mode() & 0o777,
                0o755
            );
            let mut t: Vec<_> = fs::read_dir(d.join("tests"))
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            t.sort();
            assert_eq!(t, [".mutate-ignore.json", "f.txt", "t.bats"]);
            let sub: Vec<_> = fs::read_dir(d.join("sub"))
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert_eq!(sub, ["keep.txt"]); // sub/.git と sub/__pycache__ は、深い階層でも除く
        }
        let base = ws.base().to_path_buf();
        assert!(base.file_name().unwrap().to_string_lossy().starts_with("mutsh-"));
        drop(ws);
        assert!(!base.exists(), "drop で全部消える");
    }

    #[test]
    fn copy_tree_does_not_copy_into_itself_when_the_destination_is_inside_the_source() {
        let src = tempfile::tempdir().unwrap();
        fs::write(src.path().join("a.sh"), "x").unwrap();
        let inside = src.path().join("tmp-base");
        fs::create_dir(&inside).unwrap();
        copy_tree(src.path(), &inside.join("w0"), &inside).unwrap();
        assert!(inside.join("w0/a.sh").exists() && !inside.join("w0/tmp-base").exists());
    }

    #[test]
    fn write_target_keeps_the_mode_and_never_writes_through_a_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.sh");
        fs::write(&real, "orig").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o755)).unwrap();
        write_target(&real, "changed").unwrap();
        assert_eq!(fs::read_to_string(&real).unwrap(), "changed");
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o755);

        let outside = dir.path().join("outside.sh");
        fs::write(&outside, "keep").unwrap();
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o750)).unwrap();
        let link = dir.path().join("link.sh");
        symlink(&outside, &link).unwrap();
        write_target(&link, "mutated").unwrap();
        assert_eq!(fs::read_to_string(&outside).unwrap(), "keep"); // リンク先は変わらない
        assert!(!fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(&link).unwrap(), "mutated");
        assert_eq!(fs::metadata(&link).unwrap().permissions().mode() & 0o777, 0o750);
    }

    // ---- run_mutant / execute

    const TEXT: &str = "echo a\n";
    /// 対象に killme が入っていれば失敗、なければ通る(件数 3)。実行のたびに run.log に1行足す。
    const FAKE_TESTS: &str = r#"echo run >> run.log; if grep -q killme t.sh; then echo "Passed: 0, Failed: 1"; exit 1; fi; echo "Passed: 3, Failed: 0""#;

    fn fake(script: &str) -> Runner {
        Runner::Ftest {
            exe: vec!["sh".into(), "-c".into(), script.into(), "--".into()],
        }
    }

    fn ctx<'a>(runner: &'a Runner, timeout: f64) -> Ctx<'a> {
        Ctx {
            text: TEXT,
            target: "t.sh",
            tests: "tests",
            lang: Lang::Bash,
            runner,
            expect: Expect::Passed(3),
            timeout: secs(timeout),
            abort: false,
        }
    }

    fn mutant(id: &str, start: usize, end: usize, repl: &str) -> Mutant {
        Mutant {
            id: id.into(),
            line: 1,
            col: start + 1,
            op: "op".into(),
            original: "echo a".into(),
            mutated: String::new(),
            start,
            end,
            repl: repl.into(),
            skip: None,
            jq: None,
        }
    }

    fn project() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("t.sh"), TEXT).unwrap();
        d
    }

    #[test]
    fn run_mutant_statuses_and_rounding() {
        let root = project();
        let ws = Workspace::new(root.path(), 1).unwrap();
        let runner = fake(FAKE_TESTS);
        let c = ctx(&runner, 30.0);
        let cancel = AtomicBool::new(false);
        let run1 = |m: &Mutant| run_mutant(&c, m, &ws.dirs[0], &cancel).unwrap().unwrap();

        let survived = run1(&mutant("s", 5, 6, "b")); // echo b: 通る
        assert_eq!(survived.status, Status::Survived);
        assert_eq!(survived.secs, round_to(survived.secs, 3)); // ミリ秒まで
        assert_eq!(run1(&mutant("k", 5, 6, "killme")).status, Status::Killed);
        // 書き換えは、その複製の対象に残る(次の mutant が上書きする)
        assert_eq!(fs::read_to_string(ws.dirs[0].join("t.sh")).unwrap(), "echo killme\n");
        // 元のプロジェクトは触らない
        assert_eq!(fs::read_to_string(root.path().join("t.sh")).unwrap(), TEXT);
    }

    #[test]
    fn check_target_syntax_passes_a_valid_target_and_reports_a_broken_one() {
        let root = project();
        let cancel = AtomicBool::new(false);
        let ok = check_target_syntax(Lang::Bash, root.path(), "t.sh", Some(&cancel)).unwrap();
        assert_eq!(ok.exit, Exit::Code(0));

        fs::write(root.path().join("t.sh"), "function f\n  echo a\nend\n").unwrap(); // fish の構文
        let bad = check_target_syntax(Lang::Bash, root.path(), "t.sh", Some(&cancel)).unwrap();
        assert_ne!(bad.exit, Exit::Code(0));
        assert!(
            bad.text.contains("t.sh"),
            "チェックの出力(どこが悪いか)を持つ: {}",
            bad.text
        );
    }

    #[test]
    fn check_target_syntax_runs_in_the_given_directory_and_does_not_touch_the_target() {
        let root = project();
        let before = fs::read_to_string(root.path().join("t.sh")).unwrap();
        let cancel = AtomicBool::new(false);
        // 相対パスは、dir を基準に読まれる
        let o = check_target_syntax(Lang::Bash, root.path(), "t.sh", Some(&cancel)).unwrap();
        assert_eq!(o.exit, Exit::Code(0));
        let missing = check_target_syntax(Lang::Bash, root.path(), "nope.sh", Some(&cancel)).unwrap();
        assert_ne!(missing.exit, Exit::Code(0), "無いファイルは通らない");
        assert_eq!(fs::read_to_string(root.path().join("t.sh")).unwrap(), before);
    }

    #[test]
    fn run_mutant_unviable_skips_the_tests() {
        let root = project();
        let ws = Workspace::new(root.path(), 1).unwrap();
        let runner = fake(FAKE_TESTS);
        let c = ctx(&runner, 30.0);
        let cancel = AtomicBool::new(false);
        let o = run_mutant(&c, &mutant("u", 5, 6, "("), &ws.dirs[0], &cancel)
            .unwrap()
            .unwrap(); // `echo (`
        assert_eq!(o.status, Status::Unviable);
        assert!(!ws.dirs[0].join("run.log").exists(), "構文エラーなら、テストは回さない");
    }

    #[test]
    fn run_mutant_survived_needs_the_same_passed_count_as_the_baseline() {
        let root = project();
        let ws = Workspace::new(root.path(), 1).unwrap();
        let runner = fake(r#"echo "Passed: 2, Failed: 0""#); // 件数が減った(途中で終わった)
        let cancel = AtomicBool::new(false);
        let o = run_mutant(&ctx(&runner, 30.0), &mutant("x", 5, 6, "b"), &ws.dirs[0], &cancel)
            .unwrap()
            .unwrap();
        assert_eq!(o.status, Status::Killed);
    }

    #[test]
    fn run_mutant_timeout_and_cancel() {
        let root = project();
        let ws = Workspace::new(root.path(), 1).unwrap();
        let runner = fake("sleep 60");
        let cancel = AtomicBool::new(false);
        let t0 = Instant::now();
        let o = run_mutant(&ctx(&runner, 0.5), &mutant("t", 5, 6, "b"), &ws.dirs[0], &cancel)
            .unwrap()
            .unwrap();
        assert_eq!(o.status, Status::Timeout);
        assert!(t0.elapsed() < secs(5.0));

        cancel.store(true, Ordering::SeqCst);
        assert!(
            run_mutant(&ctx(&runner, 30.0), &mutant("c", 5, 6, "b"), &ws.dirs[0], &cancel)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn run_mutant_checks_jq_compilation_for_jq_mutants() {
        if Command::new("jq").arg("--version").output().is_err() {
            eprintln!("skip: jq がありません");
            return;
        }
        let text = "jq -n --argjson v 1 '.a + $v'\n";
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("t.sh"), text).unwrap();
        let ws = Workspace::new(d.path(), 1).unwrap();
        let runner = fake(FAKE_TESTS);
        let c = Ctx {
            text,
            ..ctx(&runner, 30.0)
        };
        let cancel = AtomicBool::new(false);
        let prog = crate::syntax::JqProgram {
            start: text.find(".a").unwrap(),
            end: text.find("'\n").unwrap(),
            variables: vec!["v".into()],
        };
        let plus = text.find('+').unwrap();
        // `+` → `-`: 有効。`+` を消して `.a  $v`: jq の構文エラー(bash -n では見えない)
        let mut ok = mutant("ok", plus, plus + 1, "-");
        ok.jq = Some(prog.clone());
        assert_eq!(
            run_mutant(&c, &ok, &ws.dirs[0], &cancel).unwrap().unwrap().status,
            Status::Survived
        );
        let mut bad = mutant("bad", plus, plus + 1, "");
        bad.jq = Some(prog.clone());
        assert_eq!(
            run_mutant(&c, &bad, &ws.dirs[0], &cancel).unwrap().unwrap().status,
            Status::Unviable
        );
        // 変異で短くなる(`.a +` → `1 +`)と、jq に渡す範囲も縮む。計算が違うと、後ろの `'` まで渡して構文エラーになる
        let mut shorter = mutant("shorter", text.find(".a").unwrap(), plus + 1, "1 +");
        shorter.jq = Some(prog);
        assert_eq!(
            run_mutant(&c, &shorter, &ws.dirs[0], &cancel).unwrap().unwrap().status,
            Status::Survived
        );
    }

    #[test]
    fn execute_runs_jobs_in_parallel_in_separate_copies_and_reports_on_the_calling_thread() {
        let root = project();
        let ws = Workspace::new(root.path(), 2).unwrap();
        let runner = fake(&format!("sleep 0.4; {FAKE_TESTS}"));
        let c = ctx(&runner, 30.0);
        let todo: Vec<Mutant> = (0..4)
            .map(|i| mutant(&format!("m{i}"), 5, 6, if i == 3 { "killme" } else { "b" }))
            .collect();
        let cancel = AtomicBool::new(false);
        let (me, seen) = (thread::current().id(), Mutex::new(Vec::new()));
        let t0 = Instant::now();
        let interrupted = execute(&c, &ws.dirs, &todo, &cancel, |m, o| {
            assert_eq!(thread::current().id(), me);
            seen.lock().unwrap().push((m.id.clone(), o.status));
        })
        .unwrap();
        let elapsed = t0.elapsed();
        assert!(!interrupted);
        assert!(
            elapsed >= secs(0.75) && elapsed < secs(1.5),
            "2 並列で 4 件 × 0.4 秒: {elapsed:?}"
        ); // 直列なら 1.6 秒
        let mut seen = seen.into_inner().unwrap();
        seen.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            seen,
            [
                ("m0".into(), Status::Survived),
                ("m1".into(), Status::Survived),
                ("m2".into(), Status::Survived),
                ("m3".into(), Status::Killed)
            ]
        );
        // 各ワーカーは自分の複製で動く(run.log が2か所にできて、行数の合計が 4)
        let runs: usize = ws
            .dirs
            .iter()
            .map(|d| fs::read_to_string(d.join("run.log")).map_or(0, |s| s.lines().count()))
            .sum();
        assert_eq!(runs, 4);
    }

    #[test]
    fn execute_cancel_stops_running_children_and_drops_the_rest() {
        let root = project();
        let ws = Workspace::new(root.path(), 2).unwrap();
        let pids = tempfile::tempdir().unwrap();
        let runner = fake(&format!(
            "echo $$ > {}/$(basename $PWD); sleep 60",
            pids.path().display()
        ));
        let c = ctx(&runner, 120.0);
        let todo: Vec<Mutant> = (0..8).map(|i| mutant(&format!("m{i}"), 5, 6, "b")).collect();
        let cancel = AtomicBool::new(false);
        let t0 = Instant::now();
        let mut got = 0;
        let interrupted = thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(500));
                cancel.store(true, Ordering::SeqCst);
            });
            execute(&c, &ws.dirs, &todo, &cancel, |_, _| got += 1).unwrap()
        });
        assert!(interrupted && got == 0);
        assert!(t0.elapsed() < secs(5.0), "{:?}", t0.elapsed());
        for entry in fs::read_dir(pids.path()).unwrap() {
            let pid = read_pid(&entry.unwrap().path());
            assert!(!alive(pid), "実行中のテストが残っています: {pid}");
        }
    }

    #[test]
    fn execute_with_a_failure_stops_everything_and_returns_the_error() {
        let root = project();
        let ws = Workspace::new(root.path(), 2).unwrap();
        fs::remove_file(ws.dirs[0].join("t.sh")).unwrap();
        fs::remove_file(ws.dirs[1].join("t.sh")).unwrap();
        fs::remove_dir(ws.dirs[0].join("t.sh")).ok();
        let runner = fake(FAKE_TESTS);
        let c = Ctx {
            target: "no/such/dir/t.sh",
            ..ctx(&runner, 30.0)
        };
        let todo: Vec<Mutant> = (0..3).map(|i| mutant(&format!("m{i}"), 5, 6, "b")).collect();
        let e = execute(&c, &ws.dirs, &todo, &AtomicBool::new(false), |_, _| {
            panic!("結果は出ない")
        })
        .unwrap_err();
        assert!(format!("{e:#}").contains("t.sh"), "{e:#}");
    }

    #[test]
    fn exit_of_reports_a_signal_as_a_negative_number() {
        assert_eq!(exit_of(ExitStatus::from_raw(9)), Exit::Code(-9)); // SIGKILL
        assert_eq!(exit_of(ExitStatus::from_raw(3 << 8)), Exit::Code(3)); // exit 3
        assert_eq!(exit_of(ExitStatus::from_raw(0x7f)), Exit::Code(-1));
    }
}
