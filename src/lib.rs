//! mutsh: bash / fish スクリプト用のミューテーションテスト。
//!
//! バイナリ(`main.rs`)は薄いままにして、処理は lib に置く。統合テストと `examples/` からも使える。

pub mod cli;
pub mod lang;
pub mod mutants;
pub mod project;
pub mod rules;
pub mod syntax;
