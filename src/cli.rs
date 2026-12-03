//! CLI の定義。Python 版(typer)の run / list / report / ignore と同じオプションにする。
//!
//! 真偽値の対(`--pragma/--no-pragma`、`--abort/--no-abort`)は、既定と逆にする側だけを持つ
//! (`--no-pragma`、`--no-abort`)。補完は `--install-completion` ではなく `mutsh completion <SHELL>`。

use std::path::PathBuf;
use std::thread::available_parallelism;

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use crate::lang::LangChoice;

/// root からの相対パス。Python 版 0.3.1 と同じ置き場所。
pub const RESULTS: &str = "tests/mutate-results.json";
pub const LEDGER: &str = "tests/.mutate-ignore.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Strings {
    /// 文字列は変異しない(既定)
    None,
    /// URL・キー・書式など、外部コマンドに渡す文字列
    Data,
    /// data に加えて、echo / printf のメッセージ
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum JqMode {
    /// jq のプログラムは変異しない(既定)
    Skip,
    /// jq 用の演算子を、プログラムの中だけに当てる
    Ops,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RunnerChoice {
    /// テストのパスで決める(.bats なら bats、それ以外は ftest)
    Auto,
    Bats,
    Ftest,
}

#[derive(Debug, Parser)]
#[command(name = "mutsh", version, about = "bash / fish スクリプト用ミューテーションテスト")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// mutant を作るだけで、テストは実行しない
    List(ListArgs),
    /// mutant を作り、テスト(bats / ftest)を回して killed / survived を数える
    Run(RunArgs),
    /// 結果 JSON を表示する(nvim -q (mutsh report --quickfix | psub))
    Report(ReportArgs),
    /// mutant を等価として台帳に記録する。次回から実行せず、score にも含めない
    Ignore(IgnoreArgs),
    /// シェルの補完スクリプトを標準出力に出す
    Completion { shell: Shell },
}

/// list と run に共通の、mutant の作り方。
#[derive(Debug, Args)]
pub struct GenArgs {
    /// 演算子ごとに最初の1か所だけ(mutate.fish 互換)
    #[arg(long)]
    pub first_only: bool,
    /// rules.json を差し替える
    #[arg(long, value_name = "PATH")]
    pub rules: Option<PathBuf>,
    /// `# mutate: skip` を無視して全部回す
    #[arg(long)]
    pub no_pragma: bool,
    /// 文字列の変異。data=URL・キー・書式など / all=echo・printf のメッセージも
    #[arg(long, value_enum, default_value_t = Strings::None)]
    pub strings: Strings,
    /// jq プログラムの変異。ops=jq 用の演算子を当てる
    #[arg(long, value_enum, default_value_t = JqMode::Skip)]
    pub jq: JqMode,
    /// 言語。auto は拡張子で決める(.fish は fish)
    #[arg(long, value_enum, default_value_t = LangChoice::Auto)]
    pub lang: LangChoice,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// 変異させるスクリプト(bash / fish)
    pub target: PathBuf,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    #[command(flatten)]
    pub generate: GenArgs,
}

fn default_jobs() -> usize {
    available_parallelism().map_or(1, |n| n.get()).min(4)
}

#[derive(Debug, Args)]
pub struct RunArgs {
    /// 変異させるスクリプト(bash / fish)
    pub target: PathBuf,
    /// テスト(.bats、または ftest のファイル / ディレクトリ)
    pub tests: PathBuf,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// 並列数
    #[arg(short, long, default_value_t = default_jobs())]
    pub jobs: usize,
    /// 1 mutant の上限秒。0 なら max(30, ベースライン×10)
    #[arg(long, default_value_t = 0.0)]
    pub timeout: f64,
    /// 結果 JSON(既定: <root>/tests/mutate-results.json)
    #[arg(long = "out", value_name = "PATH")]
    pub results: Option<PathBuf>,
    /// 等価台帳(既定: <root>/tests/.mutate-ignore.json)
    #[arg(long, value_name = "PATH")]
    pub ledger: Option<PathBuf>,
    /// 前回の survived と新しい mutant だけ回す
    #[arg(short = 'R', long)]
    pub rerun: bool,
    /// 対象行 例: 100-150 / 42
    #[arg(long, value_name = "RANGE")]
    pub lines: Option<String>,
    /// テストを最初の失敗で止めない(既定は止める。ランナーが対応していれば)
    #[arg(long)]
    pub no_abort: bool,
    #[command(flatten)]
    pub generate: GenArgs,
    /// score がこれ未満なら終了コード1
    #[arg(long, value_name = "SCORE")]
    pub fail_under: Option<f64>,
    /// 遅い mutant と、遅いテスト(ベースライン)の上位N件を表示
    #[arg(long, default_value_t = 0, value_name = "N")]
    pub slowest: usize,
    /// テストランナー。auto は .bats なら bats、それ以外は ftest
    #[arg(long, value_enum, default_value_t = RunnerChoice::Auto)]
    pub runner: RunnerChoice,
}

#[derive(Debug, Args)]
pub struct ReportArgs {
    /// 結果 JSON(既定: <root>/tests/mutate-results.json)
    pub file: Option<PathBuf>,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// neovim の quickfix 形式で survived を出す
    #[arg(long)]
    pub quickfix: bool,
    /// 遅い mutant と、遅いテスト(ベースライン)の上位N件を表示
    #[arg(long, default_value_t = 0, value_name = "N")]
    pub slowest: usize,
}

#[derive(Debug, Args)]
pub struct IgnoreArgs {
    /// mutant の ID(report で確認)
    pub mutant_id: String,
    /// 等価と判断した理由
    #[arg(long)]
    pub reason: String,
    /// プロジェクトのルート
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// 結果 JSON(既定: <root>/tests/mutate-results.json)
    #[arg(long, value_name = "PATH")]
    pub results: Option<PathBuf>,
    /// 等価台帳(既定: <root>/tests/.mutate-ignore.json)
    #[arg(long, value_name = "PATH")]
    pub ledger: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn defaults_match_the_python_version() {
        let c = Cli::try_parse_from(["mutsh", "run", "t.sh", "t.bats"]).unwrap();
        let Command::Run(r) = c.command else { panic!("run") };
        assert_eq!(
            (r.generate.strings, r.generate.jq, r.generate.lang, r.runner),
            (Strings::None, JqMode::Skip, LangChoice::Auto, RunnerChoice::Auto)
        );
        assert!(!r.no_abort && !r.generate.no_pragma && !r.rerun && !r.generate.first_only);
        assert_eq!((r.timeout, r.slowest, r.fail_under), (0.0, 0, None));
        assert!((1..=4).contains(&r.jobs));
        assert!(r.results.is_none() && r.ledger.is_none() && r.lines.is_none());
    }

    #[test]
    fn short_flags_and_value_enums() {
        let c = Cli::try_parse_from([
            "mutsh",
            "run",
            "t.fish",
            "tests",
            "-j",
            "2",
            "-R",
            "--jq",
            "ops",
            "--strings",
            "all",
            "--runner",
            "ftest",
        ])
        .unwrap();
        let Command::Run(r) = c.command else { panic!("run") };
        assert_eq!(
            (r.jobs, r.rerun, r.generate.jq, r.generate.strings, r.runner),
            (2, true, JqMode::Ops, Strings::All, RunnerChoice::Ftest)
        );
    }

    #[test]
    fn ignore_requires_a_reason() {
        assert!(Cli::try_parse_from(["mutsh", "ignore", "abc123"]).is_err());
        assert!(Cli::try_parse_from(["mutsh", "ignore", "abc123", "--reason", "等価"]).is_ok());
    }

    #[test]
    fn report_file_is_optional() {
        let c = Cli::try_parse_from(["mutsh", "report", "--quickfix"]).unwrap();
        let Command::Report(r) = c.command else {
            panic!("report")
        };
        assert!(r.file.is_none() && r.quickfix);
    }
}
