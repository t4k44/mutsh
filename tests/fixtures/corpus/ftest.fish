function ftest --description '指定ディレクトリ内の test_*.fish または指定テストファイルを実行する'
    set -l scrname "ftest"
    set -l scr_ver "0.1.1"

    argparse -n $scrname 'h/help' 'V/version' 'abort' -- $argv
    or return 1

    if set -q _flag_help
        echo "Usage: $scrname [-h|--help] [-V|--version] [--abort] [target...]"
        echo ""
        echo "Options:"
        echo "  -h, --help     このヘルプを表示します"
        echo "  -V, --version  バージョンを表示します"
        echo "      --abort    最初の FAIL で実行を中断します（終了ステータスは 1）"
        echo ""
        echo "Arguments:"
        echo "  target         テストディレクトリ（デフォルト: ./tests）または .fish ファイル（複数指定可）"
        return 0
    end

    if set -q _flag_version
        echo "$scrname: $scr_ver"
        return 0
    end

    # ターゲットの検証は、ヘルパー関数を定義する前に行う（早期 return で何も残さないため）
    set -l targets $argv
    test (count $targets) -eq 0; and set targets ./tests
    set -l test_files

    for target in $targets
        set -l resolved (path resolve "$target")

        if test -f "$resolved"
            set -a test_files "$resolved"
        else if test -d "$resolved"
            set -l dir_tests "$resolved"/test_*.fish
            if test (count $dir_tests) -eq 0
                echo "No test_*.fish files found in: $resolved" >&2
                return 1
            end
            set -a test_files $dir_tests
        else
            echo "Test target not found: $target" >&2
            return 1
        end
    end

    set -g __ftest_pass_count 0
    set -g __ftest_fail_count 0

    function __ftest_pass --argument-names label
        set -g __ftest_pass_count (math $__ftest_pass_count + 1)
        echo (set_color green)"  PASS"(set_color normal) " $label"
    end

    function __ftest_fail --argument-names label
        set -l detail $argv[2..-1]
        set -g __ftest_fail_count (math $__ftest_fail_count + 1)
        echo (set_color red)"  FAIL"(set_color normal) " $label" >&2
        for line in $detail
            echo "    $line" >&2
        end
    end

    function assert_eq --argument-names expected actual label
        if test "$expected" = "$actual"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected: $expected" "actual  : $actual"
        end
    end

    function assert_status --argument-names expected_code actual_code label
        if not string match -qr -- '^-?\d+$' "$expected_code"; or not string match -qr -- '^-?\d+$' "$actual_code"
            __ftest_fail "$label" "ステータスは整数で指定してください" "expected status: $expected_code" "actual status  : $actual_code"
        else if test "$expected_code" -eq "$actual_code"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected status: $expected_code" "actual status  : $actual_code"
        end
    end

    function assert_contains --argument-names needle haystack label
        # needle はリテラルとして扱う（* ? [ をグロブ解釈しない）
        set -l pattern (string escape --style=regex -- "$needle")
        if string match -qr -- "$pattern" "$haystack"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected substring: $needle" "in actual         : $haystack"
        end
    end

    function assert_empty --argument-names actual label
        if test -z "$actual"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected empty, but got: $actual"
        end
    end

    function assert_not_empty --argument-names actual label
        if test -n "$actual"
            __ftest_pass "$label"
        else
            __ftest_fail "$label" "expected non-empty, but got empty"
        end
    end

    for f in $test_files
        if set -q _flag_abort; and test $__ftest_fail_count -gt 0
            break
        end

        echo (set_color blue)(basename $f)":"(set_color normal)

        set -l syntax_err (fish --no-execute "$f" 2>&1 | string collect)
        if test $pipestatus[1] -ne 0
            __ftest_fail "構文チェック失敗: "(basename $f) "fish --no-execute でエラーが発生しました" (string split \n -- "$syntax_err")
            continue
        end

        functions -q setup;    and functions -e setup
        functions -q teardown; and functions -e teardown

        # source 前の test_* を控え、差分（このファイルが定義したもの）だけを実行・削除する
        set -l funcs_before (functions -n | string match -r '^test_\S+')

        source "$f"

        set -l file_test_funcs
        for fn in (functions -n | string match -r '^test_\S+')
            contains -- $fn $funcs_before; or set -a file_test_funcs $fn
        end

        for fn in $file_test_funcs
            if set -q _flag_abort; and test $__ftest_fail_count -gt 0
                break
            end

            set -l asserts_before (math $__ftest_pass_count + $__ftest_fail_count)
            functions -q setup; and setup
            $fn
            functions -q teardown; and teardown

            # アサーションが1件も実行されていない = 途中で異常終了した可能性がある
            if test (math $__ftest_pass_count + $__ftest_fail_count) -eq $asserts_before
                __ftest_fail "$fn" "アサーションが1件も実行されませんでした"
            end
        end

        if test (count $file_test_funcs) -gt 0
            functions -e $file_test_funcs
        end
    end

    echo "---"
    echo "Passed: $__ftest_pass_count, Failed: $__ftest_fail_count"

    set -l rc 0
    test $__ftest_fail_count -gt 0; and set rc 1

    # 成功・失敗にかかわらず後片付けする
    functions -e setup teardown __ftest_pass __ftest_fail assert_eq assert_status assert_contains assert_empty assert_not_empty
    set -e __ftest_pass_count __ftest_fail_count

    return $rc
end
