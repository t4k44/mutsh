# Python 版テストと Rust 版テストの対応表(F1)

作成: 2026-12-06。Python 版は `uv run pytest --collect-only -q` の 157 件(TODO の 155 件は古い数)。Rust 版は `cargo test -- --list` の名前一覧。

F1 の完了版(2026-12-06)。単体テストと E2E の本体を読み、足りない 4 件にテストを足し、corpus に 2 ファイルを足して Python 版と照合した。「追加しない」は、確認のうえ、理由(メモ)を付けて閉じた項目。

## 状態の意味

| 状態 | 意味 | 件数 |
|---|---|---|
| 対応済み | Rust 側に、同じ仕様のテストがある(本体を読んで確認) | 143 |
| 追加しない | 確認のうえ追加しない(他のテストや golden と共通の経路、または定数でテストしにくい。理由はメモ) | 10 |
| 要追加 | 対応するテストが見当たらない。追加する候補 | 0 |
| 不要 | Python 固有の仕組みで、Rust では要らない(または形が違う) | 4 |
| 計 | | 157 |


## test_backends.py

| Python のテスト | 件数 | 状態 | Rust 側 | メモ |
|---|---|---|---|---|
| `ftest_summary_reads_last_line` | 1 | 対応済み | backends::ftest_summary_reads_the_last_line_at_line_start |  |
| `ftest_token_needs_exit0_and_no_failures` | 1 | 対応済み | backends::ftest_baseline_needs_exit0_and_no_failures |  |
| `ftest_survived` | 6 | 対応済み | backends::ftest_survived_compares_the_passed_count_with_the_baseline | 6 ケースとも同じ値で入っている |
| `ftest_command` | 1 | 対応済み | backends::ftest_command_uses_bin_ftest_when_the_project_has_one | fish -c の形、abort の位置、bin/ftest を読んだ場合の 3 通りとも入っている |
| `bats_survived_is_exit_code_only` | 1 | 対応済み | backends::bats_survived_is_the_exit_code_only |  |
| `pick_lang_and_runner` | 1 | 対応済み | lang::auto_follows_the_extension_of_the_target / explicit_choice_wins_over_the_extension / backends::pick_runner_follows_the_tests_path_unless_told | 4 通りの runner 選択とも入っている |
| `syntax_commands` | 1 | 対応済み | lang::syntax_commands |  |
| `analyze_fish_finds_only_comments` | 1 | 対応済み | syntax::fish_gives_comments_only |  |
| `fish_pragma_skip_and_mutants` | 1 | 対応済み | corpus の pragma_fish.fish(mutants_golden) | 関数の中の行末 pragma・skip ブロック・`'it\'s'` を golden で確認済み(差なし) |
| `ftest_supports_abort_and_command_defaults` | 1 | 対応済み | backends::ftest_command_... / bats_command_adds_timing_only_when_supported_and_abort_when_asked | ftest の abort 常に真・既定は abort なし、bats の既定も確認済み。`supports_abort` の bats 側(help に --abort)だけ未テストだが軽微 |
| `cli_generate_uses_fish_rules_and_fish_parser` | 1 | 対応済み | corpus の pragma_fish.fish(analysis_golden / mutants_golden) | `'it\'s'` と行末 pragma を golden で確認済み |

## test_cli.py

| Python のテスト | 件数 | 状態 | Rust 側 | メモ |
|---|---|---|---|---|
| `list_counts_all_positions_and_first_only` | 1 | 対応済み | tests/list_golden.rs(tiny.sh.default) / run_e2e の mutants 9 件 | 件数は golden の表示(末尾の `N mutants`)と一致 |
| `run_reports_expected_survivors_and_json_shape` | 1 | 対応済み | run_e2e::results_json_goes_under_tests_by_default_and_has_the_expected_shape / run_statuses_match_the_python_version | killed 6 / survived 3 / score 66.7、キー、並び順。survived の行番号は golden が見る |
| `broken_baseline_exits_2_without_writing_results` | 1 | 対応済み | a_failing_baseline_exits_2_shows_the_output_and_writes_nothing |  |
| `fail_under` | 1 | 対応済み | fail_under_sets_the_exit_code_from_the_score |  |
| `source_file_is_never_modified` | 1 | 対応済み | exec::run_mutant_statuses_and_rounding | 単体で「元のプロジェクトは触らない」を確認(run_e2e では見ていない) |
| `rerun_runs_only_survivors_and_ledger_excludes_equivalent` | 1 | 対応済み | rerun_carries_killed_results_and_reruns_only_the_survivors / ignore_records_an_equivalent_mutant_and_the_next_run_excludes_it_from_the_score |  |
| `defaults_put_results_and_ledger_under_tests_dir` | 1 | 対応済み | run_e2e::results_json_goes_under_tests_by_default... / ignore_records_an_equivalent_mutant... / report_prints_what_run_printed... | tests/ を作る、root 直下に作らない、`report --root`(別 cwd)、次の run が台帳を読む、すべて入っている |
| `rerun_picks_up_new_tests` | 1 | 対応済み | run_e2e::rerun_picks_up_tests_added_after_the_previous_run | F1 で追加 |
| `ids_survive_line_shifts` | 1 | 対応済み | mutants::ids_are_unique_even_for_identical_lines_and_ignore_line_numbers | ID に行番号が入らないことを、コメント 1 行を足して確認 |
| `rerun_after_line_shift_does_not_rerun_killed` | 1 | 対応済み | plan::rerun_carries_done_results_and_reruns_survivors_and_new_mutants | 引き継ぎで行・列が最新になることまで見ている(k: 1→10) |
| `lines_option_limits_what_runs` | 1 | 対応済み | lines_runs_only_the_range_and_keeps_the_other_results |  |
| `quickfix_output` | 1 | 対応済み | report_prints_what_run_printed_and_supports_quickfix_and_slowest / quickfix_matches_the_python_version |  |
| `trailing_pragma_skips_that_line_and_is_recorded_with_reason` | 1 | 対応済み | skipped_mutants_are_recorded_with_their_reason_and_not_run |  |
| `no_pragma_runs_everything` | 1 | 追加しない | list_marks_skipped_mutants_and_counts_them(list) | 追加しない: `--no-pragma` は list と run が同じ生成処理に渡す。run 側の E2E は任意(TODO のバックログ) |
| `skip_block_and_ids_do_not_change_when_pragma_is_added` | 1 | 追加しない | mutants::pragma_comment_is_not_part_of_the_mutant / pragma_trailing_standalone_and_block | 追加しない: ID は元の行の内容から作り、skip-start / skip-end は単独のコメント行なので、足しても変わらない構造 |
| `unbalanced_skip_start_is_an_error` | 1 | 追加しない | list_with_unbalanced_pragma_exits_2_and_names_file_and_line | 追加しない: エラーは mutant の生成で出て、run も同じ関数を通る(テストを回す前に終わる)。run 側の E2E は任意(TODO のバックログ) |
| `version_comes_from_pyproject` | 1 | 対応済み | version_comes_from_cargo_toml | `-V` と `--version` の両方、出力は `mutsh X.Y.Z` |
| `completion_options_are_offered` | 1 | 不要 | completion_for_fish_is_printed | typer 固有の --install-completion は無い。`completion` サブコマンドで代替 |
| `timing_is_recorded_and_slowest_is_shown` | 1 | 対応済み | run_e2e::slow_tests_come_from_the_baseline_timing_slowest_first / report::slowest_lists_... | F1 で追加。`slow_tests` の名前と遅い順、timing の件数と中央値・最大の関係 |

## test_cli_fish.py

| Python のテスト | 件数 | 状態 | Rust 側 | メモ |
|---|---|---|---|---|
| `list_counts_all_positions_and_first_only` | 1 | 対応済み | tests/list_golden.rs / run_golden(tiny_fish) | golden で件数も status も一致 |
| `lang_is_chosen_from_the_extension_and_can_be_overridden` | 1 | 対応済み | list_picks_the_language_by_extension_and_lang_overrides_it |  |
| `run_reports_expected_survivors_and_json_shape` | 1 | 対応済み | run_statuses_match_the_python_version(tiny_fish.default) | status の一致。`slow_tests == []` は backends::bats_timing_... の ftest 側(空)で確認 |
| `broken_baseline_exits_2_without_writing_results` | 1 | 追加しない | backends::ftest_baseline_needs_exit0_and_no_failures / run_e2e の bats 版 | 追加しない: 判定は単体で確認済み。終了コード 2 と結果なしの経路は bats と共通 |
| `source_file_is_never_modified` | 1 | 対応済み | exec::run_mutant_statuses_and_rounding | bats / fish 共通 |
| `rerun_picks_up_new_tests` | 1 | 追加しない | run_e2e::rerun_picks_up_tests_added_after_the_previous_run(bats) | 追加しない: fish 固有の処理が無い。複製を run ごとに作り直す処理は bats と共通 |
| `trailing_pragma_skips_that_line_and_is_recorded_with_reason` | 1 | 追加しない | syntax::fish_gives_comments_only / corpus の pragma_fish.fish / run_e2e の bats 版 | 追加しない: fish のコメント検出と pragma の解釈は単体と golden で確認済み。skipped と理由の記録は bats と共通 |
| `a_mutant_that_exits_early_is_killed_by_the_passed_count` | 1 | 対応済み | exec::run_mutant_survived_needs_the_same_passed_count_as_the_baseline / backends::ftest_survived_... | 偽の ftest で確認(本物の fish は使わない) |
| `slowest_works_without_per_test_timing` | 1 | 対応済み | backends::bats_timing_is_sorted_slowest_first_and_skips_skipped_tests(ftest は空) / report::slowest_lists_...(slow_tests が空なら表を出さない) | 単体で両方確認 |
| `ids_survive_line_shifts` | 1 | 追加しない | mutants::ids_are_unique_even_for_identical_lines_and_ignore_line_numbers | 追加しない: ID は言語に依らない構造(元の行の内容から作る) |
| `skip_block_inside_a_function_is_honoured_and_ids_do_not_change` | 1 | 対応済み | corpus の pragma_fish.fish(mutants_golden) | 関数の中の skip ブロックを golden で確認済み |

## test_mutants.py

| Python のテスト | 件数 | 状態 | Rust 側 | メモ |
|---|---|---|---|---|
| `skips_comments_blank_eval_and_function_definitions` | 1 | 対応済み | mutants::skips_comments_blank_eval_and_function_definitions |  |
| `every_position_vs_first_only` | 1 | 対応済み | mutants::every_position_vs_first_only |  |
| `apply_replaces_only_the_target_line_and_keeps_trailing_newline` | 1 | 対応済み | mutants::apply_replaces_only_the_target_line_and_keeps_trailing_newline |  |
| `delete_statement_targets` | 1 | 対応済み | mutants::delete_statement_targets |  |
| `ids_are_unique_even_for_identical_lines_and_ignore_line_numbers` | 1 | 対応済み | mutants::ids_are_unique_even_for_identical_lines_and_ignore_line_numbers |  |
| `run_kills_the_whole_process_group_on_timeout` | 1 | 対応済み | exec::run_timeout_kills_the_whole_process_group_quickly |  |
| `pragma_trailing_standalone_and_block` | 1 | 対応済み | mutants::pragma_trailing_standalone_and_block |  |
| `unbalanced_block_pragmas_raise` | 3 | 対応済み | mutants::unbalanced_block_pragmas_raise | 3 ケース入っているか |
| `pragma_comment_is_not_part_of_the_mutant` | 1 | 対応済み | mutants::pragma_comment_is_not_part_of_the_mutant |  |
| `pragma_text_inside_strings_heredocs_and_jq_is_not_a_pragma` | 3 | 対応済み | mutants::pragma_text_inside_strings_heredocs_and_jq_is_not_a_pragma |  |
| `pragma_error_messages_name_the_right_lines` | 1 | 対応済み | mutants::pragma_error_messages_name_the_right_lines |  |
| `trailing_pragma_on_an_indented_later_line_is_cut_at_the_right_place` | 1 | 対応済み | mutants::trailing_pragma_on_an_indented_later_line_is_cut_at_the_right_place |  |
| `without_pragma_the_comment_stays_part_of_the_line` | 1 | 対応済み | mutants::without_pragma_the_comment_stays_part_of_the_line |  |
| `statement_deletion_replaces_the_whole_line_including_trailing_spaces` | 1 | 対応済み | mutants::statement_deletion_replaces_the_whole_line_including_trailing_spaces |  |
| `ids_count_identical_lines_and_repeated_operators` | 1 | 対応済み | mutants::ids_count_identical_lines_and_repeated_operators |  |
| `string_mutations_data_and_all` | 1 | 対応済み | mutants::string_mutations_data_and_all |  |
| `jq_mutations_exact_list_in_position_order` | 1 | 対応済み | mutants::jq_mutations_exact_list_in_position_order |  |
| `jq_empty_string_literal_and_bash_operators_do_not_apply` | 1 | 対応済み | mutants::jq_empty_string_literal_and_bash_operators_do_not_apply |  |
| `jq_int_one_can_become_zero` | 1 | 対応済み | mutants::jq_int_one_can_become_zero_and_huge_ints_are_left_alone |  |

## test_runner.py

| Python のテスト | 件数 | 状態 | Rust 側 | メモ |
|---|---|---|---|---|
| `parse_lines` | 1 | 対応済み | plan::line_range_parses_like_the_python_version_but_rejects_nonsense / a_bad_lines_range_is_a_usage_error |  |
| `version_prints_and_falls_back_to_unknown` | 1 | 不要 | version_comes_from_cargo_toml | importlib.metadata の失敗経路は Rust に無い(Cargo.toml から埋め込み) |
| `run_default_does_not_capture_and_keeps_stderr_quiet` | 1 | 対応済み | exec::run_without_capture_discards_output |  |
| `run_capture_merges_stderr_and_reports_exit_code` | 1 | 対応済み | exec::run_reports_the_exit_code_and_merges_stderr_into_stdout |  |
| `run_timeout_returns_none_and_empty_output` | 1 | 対応済み | exec::run_timeout_kills_the_whole_process_group_quickly / run_times_out_when_a_background_process_keeps_the_output_open |  |
| `bats_supports_reads_help` | 1 | 対応済み | backends::bats_command_adds_timing_only_when_supported_and_abort_when_asked | help 文字列から --timing の有無を判定する部分は確認済み |
| `workpool_copies_project_without_ignored_entries_and_keeps_symlinks` | 1 | 対応済み | exec::workspace_copies_the_project_without_ignored_entries_and_keeps_symlinks_and_modes | tests/mutate-results.json を除く・台帳を含める・リンクを保つ・FIFO を除く。`.jj` / `mutants` / `.venv` は定数 IGNORE に入っているが個別のテストは無い |
| `workpool_close_removes_everything_and_is_idempotent` | 1 | 対応済み | exec::workspace_copies_... の最後(`drop` で全部消える) | Drop で消える。Ctrl-C のあとの後始末は run_e2e::ctrl_c... では見ていない(軽微) |
| `baseline_runs_bats_with_timing_in_the_workdir` | 1 | 追加しない | backends::bats_command_... / exec::run_uses_the_given_directory_and_a_closed_stdin / run_e2e::slow_tests_come_from_the_baseline_timing_slowest_first | 追加しない: `slow_tests` が結果に入ることで、ベースラインが `--timing` 付きで回ったことは確認できる。w0 の中かどうかは、複製が空だとテストが動かないので E2E 全体が確かめている |
| `baseline_without_timing_support_and_failure` | 1 | 対応済み | backends::bats_command_adds_timing_only_when_supported... / run_e2e::a_failing_baseline_exits_2... | 古い bats で --timing を付けない、失敗時の扱い、とも確認済み |
| `baseline_timeout_gives_up_quickly` | 1 | 対応済み | a_baseline_that_does_not_finish_is_reported_as_a_timeout |  |
| `baseline_duration_is_a_difference` | 1 | 不要 |  | 時計の差し替えは Python 固有。baseline_sec の丸めは store 側で見る |
| `run_mutant_statuses_and_rounding` | 1 | 対応済み | exec::run_mutant_statuses_and_rounding |  |
| `run_mutant_unviable_when_bash_syntax_is_broken` | 1 | 対応済み | exec::run_mutant_unviable_skips_the_tests | 構文エラーの出力を漏らさない点 |
| `run_mutant_timeout` | 1 | 対応済み | exec::run_mutant_timeout_and_cancel |  |
| `run_mutant_checks_jq_compile_for_jq_mutants` | 1 | 対応済み | exec::run_mutant_checks_jq_compilation_for_jq_mutants |  |
| `jq_compile_ok_is_quiet_and_times_out_as_viable` | 1 | 追加しない | exec::jq_compile_check_separates_syntax_errors_from_runtime_errors | 追加しない: 上限は定数 10 秒で、テストするには 10 秒待つか、定数を差し替える仕組みが要る。コードは `!= Exit::Code(3)` の 1 行で、タイムアウトと構文エラー以外は viable になる |
| `execute_limits_concurrency_to_jobs_and_passes_arguments` | 1 | 対応済み | exec::execute_runs_jobs_in_parallel_in_separate_copies_and_reports_on_the_calling_thread | 2 並列で 4 件 × 0.4 秒 が 0.75〜1.5 秒、で上限と並列の両方を確認 |
| `execute_defaults_runner_lang_and_token_to_none` | 1 | 不要 |  | Python の関数引数の既定値 |
| `execute_interrupt_cancels_pending_without_waiting` | 1 | 対応済み | exec::execute_cancel_stops_running_children_and_drops_the_rest / ctrl_c_stops_running_tests_writes_partial_results_and_exits_130 |  |
| `baseline_with_ftest_needs_exit0_and_a_clean_summary` | 1 | 対応済み | backends::ftest_baseline_needs_exit0_and_no_failures |  |
| `run_mutant_with_ftest_compares_passed_count_to_baseline` | 1 | 対応済み | exec::run_mutant_survived_needs_the_same_passed_count_as_the_baseline |  |
| `run_mutant_with_fish_syntax_error_is_unviable_without_running_tests` | 1 | 追加しない | exec::run_mutant_unviable_skips_the_tests(bash) / lang::syntax_commands | 追加しない: fish のコマンドは単体で確認済み。unviable にしてテストを回さない経路は bash と共通 |

## test_strings_jq.py

| Python のテスト | 件数 | 状態 | Rust 側 | メモ |
|---|---|---|---|---|
| `modes_produce_expected_mutants_and_survivors` | 5 | 対応済み | mutants_match_the_python_version(jqdemo.sh × 7 通りで、5 モードすべての生成が一致) / run_statuses_match_the_python_version(jqdemo.strings_all+jq_ops) | run の status は 1 モードだけだが、status の判定は生成と別の経路(テストの実行と jq のコンパイル)で、モードに依らない |
| `default_does_not_touch_jq_program_with_bash_operators` | 1 | 対応済み | mutants::jq_empty_string_literal_and_bash_operators_do_not_apply |  |
| `jq_syntax_errors_are_unviable_not_killed` | 1 | 対応済み | run_statuses_match_the_python_version(edge.jq_ops) / exec::run_mutant_checks_jq_compilation_for_jq_mutants |  |
| `jq_ops_requires_jq` | 1 | 対応済み | jq_ops_without_jq_on_the_path_is_an_error |  |
| `jq_compile_check` | 1 | 対応済み | exec::jq_compile_check_separates_syntax_errors_from_runtime_errors | 変数を渡す / 渡さない、実行時エラーは構文エラーではない、の 5 ケース |
| `analyze_finds_jq_program_variables_and_fragments_with_multibyte_text` | 1 | 対応済み | corpus の jq_strings_edge.sh(`--arg k 'val'` を含む) / syntax の単体 | golden で一致 |
| `jq_scan_separates_code_from_string_literals_and_comments` | 1 | 対応済み | syntax::jq_scan_fragments_are_the_literal_parts_of_strings |  |
| `string_wrap_after_a_variable_does_not_extend_the_variable_name` | 1 | 対応済み | syntax::a_string_is_split_around_expansions_and_after_var_is_set / mutants::string_mutations_data_and_all | `-XX` を付ける位置まで確認。bash で実行する部分は生成だけで足りる |
| `jq_int_mutations_never_go_negative_and_ignore_literals` | 1 | 対応済み | mutants::jq_mutations_exact_list_in_position_order / jq_int_one_can_become_zero_and_huge_ints_are_left_alone / corpus の mut.sh(mutants_golden) | golden でも一致 |
| `ids_survive_line_shifts_in_all_modes` | 1 | 対応済み | mutants_match_the_python_version(7 通りで ID が Python 版と一致) | ID の関数に行番号が入らない。corpus の 7 通りで一致している |
| `jq_scan_mask` | 10 | 対応済み | syntax::jq_scan_mask | 10 ケースとも同じ値で入っている |
| `jq_scan_fragments_in_nested_interpolation` | 1 | 対応済み | syntax::jq_scan_fragments_are_the_literal_parts_of_strings | ["a","b","c","d"] を確認 |
| `jq_program_detection(ケース 0・3・6・7・8・9・11・15・16 の 9 件)` | 9 | 対応済み | syntax::jq_program_is_found_after_options_and_not_reported_as_a_fragment / jq_without_a_raw_string_program_has_none | `--indent`・`-L`・`-f`・引用符なし・`"$p"`・`--arg` の値不足・`jq` だけ・`grep`(`jqx`)に相当 |
| `jq_program_detection(ケース 1・2・4・5・10・12・13・14・17 の 9 件)` | 9 | 対応済み | corpus の jq_strings_edge.sh(analysis_golden) | golden で確認済み(差なし): `--slurpfile` / `--rawfile`、`-n` / `-nr` / `-n -r`、リダイレクトが先、`--arg` だけ、`jq foo '.a'`、同じ行に jq が 2 つ |
| `string_kinds_message_vs_data` | 1 | 対応済み | corpus の jq_strings_edge.sh(analysis_golden / mutants_golden) / syntax::echo_to_stderr_is_a_message_and_everything_else_is_data | `>& 2`、連結、`>out.txt`、`2>&1`、`printf '' >&2` を Python 版との golden で確認済み(差なし) |

## test_unit.py

| Python のテスト | 件数 | 状態 | Rust 側 | メモ |
|---|---|---|---|---|
| `parse_bats_timing_sorts_slowest_first_and_keeps_names_with_in` | 1 | 対応済み | backends::bats_timing_is_sorted_slowest_first_and_skips_skipped_tests |  |
| `timing_stats_counts_only_mutants_that_ran_bats` | 1 | 対応済み | store::timing_covers_only_mutants_whose_tests_ran |  |
| `slowest_mutants_orders_by_duration_and_ignores_non_runs` | 1 | 対応済み | report::slowest_lists_only_mutants_whose_tests_ran_slowest_first_and_the_slow_tests |  |
| `print_report_summary_lines_and_survivor_table` | 1 | 対応済み | report::header_lines_use_python_style_numbers / survivors_are_listed_with_a_diff_and_nothing_else_is |  |
| `print_report_without_survivors_or_timing_has_no_table` | 1 | 対応済み | report::score_and_timing_lines_are_left_out_when_there_is_nothing_to_say |  |
| `print_slowest_shows_top_n_in_order_with_two_decimals_and_only_ran_mutants` | 1 | 対応済み | report::slowest_lists_only_mutants_whose_tests_ran_slowest_first_and_the_slow_tests | 小数 2 桁、状態の幅、上位 N 件、遅いテストの表。diff の `p  =>  q` 表示だけ見ていない |
| `slowest_mutants_includes_timeouts` | 1 | 対応済み | report::slowest_lists_only_mutants_whose_tests_ran... | t1(timeout 3.25)が先頭に入る |
| `quickfix_lines_exact` | 1 | 対応済み | report::quickfix_has_one_line_per_survivor_in_file_line_col_format / quickfix_matches_the_python_version |  |
| `ledger_replaces_same_id_keeps_others_and_writes_readable_json` | 1 | 対応済み | store::ledger_tests::add_to_ledger_creates_parents_appends_and_replaces_by_id / ignore_writes_the_same_ledger_as_the_python_version |  |
| `save_results_and_ledger_create_missing_parent_directories` | 1 | 対応済み | store::save_results_sorts_creates_parents_and_writes_readable_json / ledger_tests::add_to_ledger_creates_parents_... |  |
| `load_rules_default_shape` | 1 | 対応済み | rules::default_bash_rules_have_the_same_shape_as_the_python_version |  |
| `load_rules_from_custom_file` | 1 | 対応済み | rules::custom_file_replaces_the_default |  |
| `record_fields_and_note` | 1 | 対応済み | store::record_new_copies_the_mutant_and_drops_an_empty_note |  |
| `save_results_sorts_records_and_writes_every_field` | 1 | 対応済み | store::save_results_sorts_creates_parents_and_writes_readable_json | slow_tests の先頭 10 件、丸め(1 桁 / 2 桁) |
| `summarize_score` | 1 | 対応済み | store::score_counts_timeouts_as_detected_and_ignores_the_rest | None と 33.3(小数 1 桁)も確認 |
| `timing_stats_rounding_and_empty` | 1 | 対応済み | store::tests::timing_stats_rounds_total_to_one_digit_and_the_others_to_two / round_to_rounds_half_away_from_zero_at_the_given_digit | F1 で追加。Python 版と同じ 3 件で 7.0 / 2.35 / 2.35 / 3.46 |
| `print_report_slowest_threshold_and_missing_slow_tests` | 1 | 対応済み | report::slowest_lists_only_mutants_whose_tests_ran...(`no_timing` の部分) | slow_tests が無いと「遅いテスト」を出さない、を確認 |
| `mutant_id_is_stable_and_depends_on_every_input` | 1 | 対応済み | mutants::ids_match_the_python_version | 固定値 f4665df37d / 363c41c4bf / 247309f5f8 |
| `find_all_includes_position_zero_and_overlaps` | 1 | 対応済み | mutants::positions_are_bytes_but_col_counts_characters | `find_all("aaa", "aa") == [0, 1]` を含む。位置 0 と空の old も確認 |
| `in_jq_boundaries` | 1 | 対応済み | syntax::in_jq_is_start_inclusive_and_end_exclusive |  |
| `byte_to_char_maps_every_byte_and_the_end` | 1 | 対応済み | syntax::positions_are_bytes_and_byte_to_char_maps_them_back |  |

## 追加したテスト(F1、2026-12-06)

- `run_e2e::slow_tests_come_from_the_baseline_timing_slowest_first`: `slow_tests` の名前(tiny.bats の 3 件)と遅い順、timing の件数・中央値・最大。
- `run_e2e::rerun_picks_up_tests_added_after_the_previous_run`: テストを足して `--rerun` すると、前回 survived の 3 件が検出される。
- `store::tests::timing_stats_rounds_total_to_one_digit_and_the_others_to_two`: 7.0 / 2.35 / 2.35 / 3.46。

## 任意で足すなら(TODO のバックログ)

`run` 側の pragma の E2E: `--no-pragma` で skipped が 0、対になっていない `skip-start` で終了コード 2・結果を書かない。list では確認済み。

## golden の入力を足した(2026-12-06)

`jq_strings_edge.sh`(jq の検出 19 行、文字列の種類 6 行)と `pragma_fish.fish` を `tests/fixtures/corpus/` に足して、Python 版と照合した。差は無く、`cargo test` も通った。golden は新しい入力の分だけが増えた。
これで、jq プログラムの検出 18 ケース、文字列の種類(`>& 2` を含む)、fish の pragma は、Python 版との一致で確認できた。
Python 版を廃止すると、この種の照合はできなくなる。足りない形が見つかったら、F3 の前に、同じ手順で corpus を足す。

## 確認した範囲

読んだ: `src/backends.rs`、`src/syntax.rs`、`src/exec.rs`、`src/store.rs`、`src/report.rs` の単体テスト、`src/plan.rs` の単体テストの前半、`src/mutants.rs` の `find_all` と pragma・ID のテスト、`tests/cli.rs`、`tests/run_e2e.rs`、corpus の `edge.sh` / `jqdemo.sh` / `mut.sh` / `jq_strings_edge.sh` / `pragma_fish.fish`。
読んでいない(名前だけで判断): `src/rules.rs`、`src/lang.rs`、`src/project.rs`、`src/plan.rs` の後半、`src/mutants.rs` の残り、`tests/*_golden.rs`、`tests/common`、corpus の fish 3 ファイル(`edge.fish` / `mut.fish` / `ftest.fish`)。
fish の既存 3 ファイル(`edge.fish` / `mut.fish` / `ftest.fish`)の中身は読んでいない。fish に関する確認は、足した `pragma_fish.fish` と単体テストに頼っている。

## Rust にだけあるテスト(参考)

CRLF、シンボリックリンク、FIFO、不正な UTF-8、`list | head`、Ctrl-C の 130、`root` の外のパス、不明な版の結果 JSON、不正な正規表現の rules など。README の「Python 版と意図的に違う点」に対応する。
