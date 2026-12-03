//! Python 版(mutate)の解析結果を正解として、同じ入力で同じ結果になるかを確かめる。
//!
//! 入力は `tests/fixtures/analysis/`、正解は `tests/golden/analysis/<入力のファイル名>.json`。
//! 正解は `tools/regen_golden.fish PATH/TO/mutate` で Python 版から作り直せる。
//! Rust で自然に書いた結果が Python 版と違ってよいときは、正解の方を作り直す(理由をコミットに書く)。

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use mutsh::lang::LangChoice;
use mutsh::{rules, syntax};
use serde_json::Value;

fn names(dir: &Path, suffix: &str) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .trim_end_matches(suffix)
                .to_string()
        })
        .collect()
}

#[test]
fn analysis_matches_the_python_version() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let (fixtures, golden) = (tests.join("fixtures/analysis"), tests.join("golden/analysis"));
    assert_eq!(
        names(&fixtures, ""),
        names(&golden, ".json"),
        "入力と正解が対応していません(regen_golden.fish)"
    );

    for name in names(&fixtures, "") {
        let path = fixtures.join(&name);
        let text = fs::read_to_string(&path).unwrap();
        let lang = LangChoice::Auto.pick(&path);
        let rules = rules::load(None, lang).unwrap();
        let got = syntax::dump_json(&text, lang.name(), &lang.analyze(&text, &rules).unwrap());
        let want: Value =
            serde_json::from_str(&fs::read_to_string(golden.join(format!("{name}.json"))).unwrap()).unwrap();
        assert_eq!(got, want, "{name}");
    }
}
