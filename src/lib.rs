//! mutsh: bash / fish スクリプト用のミューテーションテスト。
//!
//! バイナリ(`main.rs`)は薄いままにして、処理は lib に置く。統合テストと `examples/` からも使える。

pub mod backends;
pub mod cli;
pub mod exec;
pub mod lang;
pub mod mutants;
pub mod plan;
pub mod project;
pub mod report;
pub mod rules;
pub mod store;
pub mod syntax;
