//! 言語(bash / fish)の選択。B 段階以降で、構文チェックのコマンドと解析(tree-sitter)もここに足す。

use std::path::Path;

use anyhow::Result;
use clap::ValueEnum;

use crate::rules::Rules;
use crate::syntax::{self, Analysis};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LangChoice {
    /// 対象の拡張子で決める(.fish なら fish、それ以外は bash)
    Auto,
    Bash,
    Fish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Bash,
    Fish,
}

impl LangChoice {
    pub fn pick(self, target: &Path) -> Lang {
        match self {
            LangChoice::Auto if target.extension().is_some_and(|e| e == "fish") => Lang::Fish,
            LangChoice::Auto | LangChoice::Bash => Lang::Bash,
            LangChoice::Fish => Lang::Fish,
        }
    }
}

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Lang::Bash => "bash",
            Lang::Fish => "fish",
        }
    }

    /// コメント・文字列・jq の位置を取り出す。fish は comment だけ(Python 版と同じ)。
    pub fn analyze(self, text: &str, rules: &Rules) -> Result<Analysis> {
        match self {
            Lang::Bash => syntax::analyze(text, rules),
            Lang::Fish => syntax::analyze_fish(text),
        }
    }

    /// バイナリに埋め込んだ既定のルール(Python 版の rules.json / rules-fish.json と同じ形式)。
    pub fn default_rules(self) -> &'static str {
        match self {
            Lang::Bash => include_str!("../rules/rules.json"),
            Lang::Fish => include_str!("../rules/rules-fish.json"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_the_extension_of_the_target() {
        assert_eq!(LangChoice::Auto.pick(Path::new("a/b.fish")), Lang::Fish);
        assert_eq!(LangChoice::Auto.pick(Path::new("a/b.sh")), Lang::Bash);
        assert_eq!(LangChoice::Auto.pick(Path::new("fish")), Lang::Bash); // 拡張子ではない
        assert_eq!(LangChoice::Auto.pick(Path::new("b.fish.sh")), Lang::Bash);
    }

    #[test]
    fn explicit_choice_wins_over_the_extension() {
        assert_eq!(LangChoice::Bash.pick(Path::new("b.fish")), Lang::Bash);
        assert_eq!(LangChoice::Fish.pick(Path::new("b.sh")), Lang::Fish);
    }
}
