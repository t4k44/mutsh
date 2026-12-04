#!/usr/bin/env fish
# 変異の題材(fish)
function check --description '検査する'
    set -l name $argv[1]
    if test -n "$name"; and test -z "$argv[2]"
        echo "両方"
    end
    if test -z "$name"; or test -n "$argv[2]"
        return 1
    end
    test -f $name; and test -d $name
    if not test -e $name
        return 0
    end
    if test $n -eq 1; and test $n -ne 2
        echo gt
    end
    if test $n -gt 1; or test $n -lt 9
        set -l x (math $n + 1)
    end
    if test "$a" = "世界"; and test "$b" != x   # trailing comment
        echo hit
    end
    set -g count (math $count + 1)
    set -e old
    functions -e tmp
    echo "dup"
    echo "dup"
    test -n "$a" && test -z "$b" || echo x
    # mutate: skip 理由あり
    return 1 # mutate: skip
    set -l y (math $n + 1) # mutate: skip 行末
    # mutate: skip-start
    return 0
    # mutate: skip-end
end
