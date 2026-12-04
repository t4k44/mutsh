#!/usr/bin/env fish
# 日本語のコメント: 位置は文字単位に直す
function greet --description '挨拶する'
    set -l name 世界 # 行末コメント
    echo "こんにちは、$name!"
    echo '生の文字列 # コメントではない'
    echo "a#b"
    echo \# escaped
    if test -n "$name"; and not test -z "$name"
        return 0
    end
    switch $name
        case 世界
            echo hit
        case '*'
            echo other
    end
    for x in a b c
        echo $x # loop comment
    end
    set -l files (string split ',' -- "$argv[1]")
    begin
        echo inner
    end
    echo "$name" | string upper
    # mutate: skip
    echo skipped
    echo trailing # mutate: skip
    return 1
end
