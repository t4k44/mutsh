//! Python 版(mutate)の mutant 生成を正解として、同じ入力・同じオプションで同じ結果になるかを確かめる。
//!
//! 入力は `tests/fixtures/corpus/`、正解は `tests/golden/mutants/<入力のファイル名>.json`
//! (標準の組み合わせ `mutants::combos()` ごとの結果)。正解は `tools/regen_golden.fish PATH/TO/mutate` で作り直せる。
//! mutant の ID に入る名前は、入力のファイル名。

use std::fs;

use mutsh::lang::LangChoice;
use mutsh::{mutants, rules};
use serde_json::Value;

mod common;
use common::{names, tests_dir};

#[test]
fn mutants_match_the_python_version() {
    let tests = tests_dir();
    let (fixtures, golden) = (tests.join("fixtures/corpus"), tests.join("golden/mutants"));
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
        let want: Value =
            serde_json::from_str(&fs::read_to_string(golden.join(format!("{name}.json"))).unwrap()).unwrap();

        let combos = mutants::combos();
        let want_keys: Vec<_> = want.as_object().unwrap().keys().cloned().collect();
        let mut got_keys: Vec<_> = combos.iter().map(|(c, _)| c.to_string()).collect();
        got_keys.sort();
        assert_eq!(want_keys, got_keys, "{name}: 組み合わせの名前が違います");

        for (combo, opts) in combos {
            let got = mutants::dump_json(&text, lang, mutants::generate(&text, &name, &rules, lang, &opts)).unwrap();
            assert_eq!(got, want[combo], "{name} [{combo}]");
        }
    }
}
