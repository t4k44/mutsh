# fish: 行末 pragma(関数の中、`'...\'...'` を含む行)
function check
    if test -z $x
        return 1 # mutate: skip reason
    end
    echo 'it\'s'; test -f $x # mutate: skip reason
    # mutate: skip-start 関数の中のブロック
    set -l a (math $a + 1)
    # mutate: skip-end
    set -l b (math $b + 1)
end
