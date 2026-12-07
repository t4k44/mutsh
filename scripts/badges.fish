#!/usr/bin/env fish
set -l root (git rev-parse --show-toplevel)
mkdir -p $root/badges

function badge_color
    if test $argv[1] -ge 90
        echo brightgreen
    else if test $argv[1] -ge 75
        echo yellow
    else
        echo orange
    end
end

function write_badge
    # write_badge <label> <percent> <file>
    jq -n --arg l $argv[1] --arg m "$argv[2]%" --arg c (badge_color $argv[2]) \
        '{schemaVersion:1, label:$l, message:$m, color:$c}' > $argv[3]
end

# coverage (line)
set -l cov (cargo llvm-cov --json --summary-only | jq '.data[0].totals.lines.percent | floor')
write_badge coverage $cov $root/badges/coverage.json

# mutation score = (caught + timeout) / (caught + timeout + missed)
cargo mutants --no-shuffle -j4
set -l mut (jq '((.caught + .timeout) / (.caught + .timeout + .missed) * 100) | floor' mutants.out/outcomes.json)
write_badge mutation $mut $root/badges/mutation.json

echo "coverage=$cov% mutation=$mut%"
