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
