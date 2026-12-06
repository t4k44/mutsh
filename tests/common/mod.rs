//! 統合テストで共有する小物。
#![allow(dead_code)] // テストごとに使うものが違う

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// ディレクトリの中のファイル名(`suffix` を除いたもの)。
pub fn names(dir: &Path, suffix: &str) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .trim_end_matches(suffix)
                .to_string()
        })
        .collect()
}

/// PATH にあるか。
pub fn have(cmd: &str) -> bool {
    mutsh::exec::which(cmd).is_some()
}

/// 必要なコマンドが無ければ、理由を出して true を返す(その テストは飛ばす)。
pub fn missing(cmds: &[&str]) -> bool {
    let missing: Vec<_> = cmds.iter().filter(|c| !have(c)).collect();
    if !missing.is_empty() {
        let msg = format!("skip: {missing:?} がありません");
        if std::env::var_os("MUTSH_REQUIRE_E2E").is_some() {
            panic!("{msg}(MUTSH_REQUIRE_E2E が設定されている)");
        }
        eprintln!("{msg}");
    }
    !missing.is_empty()
}

/// ディレクトリを丸ごと複製する(実行権限を保つ)。
pub fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for e in fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            fs::copy(e.path(), to).unwrap();
        }
    }
}

/// 引数の1つが `arg` と完全に一致する、生きているプロセス(pid, コマンドライン)。ゾンビは除く。
pub fn procs_with_arg(arg: &str) -> Vec<(i32, String)> {
    let me = std::process::id() as i32;
    fs::read_dir("/proc")
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse::<i32>().ok())
        .filter(|&pid| pid != me)
        .filter_map(|pid| {
            let cmdline = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            let zombie = stat
                .rsplit_once(')')
                .is_some_and(|(_, r)| r.trim_start().starts_with('Z'));
            let args: Vec<_> = cmdline
                .split(|&b| b == 0)
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect();
            (!zombie && args.iter().any(|a| a == arg)).then(|| (pid, args.join(" ")))
        })
        .collect()
}
