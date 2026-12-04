function tiny
    if test (count $argv) -eq 0
        echo "usage: tiny NAME [EXTRA] [N]" >&2
        return 2
    end
    set -l name $argv[1]
    set -l count 1
    test -n "$argv[2]"; and test -n "$name"; and echo "extra=$argv[2]"
    set count (math $count + 1)
    echo "hello, $name"
    echo "count=$count"
end
