set -g tiny_fish (path resolve (status dirname)/../tiny.fish)
source $tiny_fish

function test_greets_with_the_name
    set -l out (tiny Bob)
    assert_eq "hello, Bob" "$out[1]" "名前を渡すと挨拶する"
end

function test_no_args_prints_usage_and_returns_2
    set -l err (tiny 2>&1 >/dev/null)
    set -l code $status
    assert_status 2 $code "名前なしは終了コード2"
    assert_contains "usage: tiny" "$err" "名前なしは使い方を出す"
end

function test_extra_is_printed
    set -l out (tiny Bob X)
    assert_eq "extra=X" "$out[1]" "第2引数があれば extra を出す"
end
