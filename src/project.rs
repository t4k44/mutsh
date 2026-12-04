//! プロジェクト(root)とパスの扱い。

use std::path::Path;

use anyhow::{Context, Result, anyhow};

/// cwd 基準で渡されたパスを、root からの相対パスにする。mutant の ID に入る `target` はこの文字列。
/// シンボリックリンクは解決してから見る(Python 版の `Path.resolve()` と同じ)。
pub fn rel_path(root: &Path, target: &Path) -> Result<String> {
    let t = target
        .canonicalize()
        .with_context(|| format!("{} を読めません", target.display()))?;
    let r = root
        .canonicalize()
        .with_context(|| format!("{} を読めません", root.display()))?;
    let rel = t
        .strip_prefix(&r)
        .map_err(|_| anyhow!("{} は root({})の外にあります", target.display(), root.display()))?;
    rel.to_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("{} は UTF-8 ではありません", rel.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn relative_to_root_even_when_given_in_other_forms() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::write(root.join("a/b/x.sh"), "").unwrap();
        fs::write(root.join("y.sh"), "").unwrap();
        assert_eq!(rel_path(root, &root.join("a/b/x.sh")).unwrap(), "a/b/x.sh");
        assert_eq!(rel_path(root, &root.join("a/../a/b/./x.sh")).unwrap(), "a/b/x.sh");
        assert_eq!(rel_path(&root.join("a"), &root.join("a/b/x.sh")).unwrap(), "b/x.sh");
        assert_eq!(rel_path(root, &root.join("y.sh")).unwrap(), "y.sh");
    }

    #[test]
    fn symlinks_are_resolved_before_taking_the_relative_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        fs::create_dir_all(root.join("real")).unwrap();
        fs::write(root.join("real/x.sh"), "").unwrap();
        std::os::unix::fs::symlink(root.join("real/x.sh"), root.join("link.sh")).unwrap();
        assert_eq!(rel_path(&root, &root.join("link.sh")).unwrap(), "real/x.sh");

        // root の外を指すリンクは、外にある
        fs::write(dir.path().join("outside.sh"), "").unwrap();
        std::os::unix::fs::symlink(dir.path().join("outside.sh"), root.join("out.sh")).unwrap();
        assert!(rel_path(&root, &root.join("out.sh")).is_err());
    }

    #[test]
    fn missing_and_outside_paths_are_errors_that_name_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let e = format!("{:#}", rel_path(dir.path(), &dir.path().join("none.sh")).unwrap_err());
        assert!(e.contains("none.sh"), "{e}");
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("z.sh"), "").unwrap();
        let e = format!("{:#}", rel_path(dir.path(), &other.path().join("z.sh")).unwrap_err());
        assert!(e.contains("z.sh") && e.contains("外"), "{e}");
    }
}
