#!/usr/bin/env fish
# リリース: バージョンを上げて、検査して、main とタグを push する(jj 用)。
# 使い方: fish scripts/release.fish (-M | -m | -p | VERSION) [-n]

function usage
    echo "使い方: fish scripts/release.fish (-M | -m | -p | VERSION) [-n]" >&2
    echo "  -M, --major    メジャーを 1 上げる(1.2.3 -> 2.0.0)" >&2
    echo "  -m, --minor    マイナーを 1 上げる(1.2.3 -> 1.3.0)" >&2
    echo "  -p, --patch    パッチを 1 上げる(1.2.3 -> 1.2.4)" >&2
    echo "  VERSION        バージョンを直接指定する(例: 0.2.0)" >&2
    echo "  -n, --dry-run  上げるバージョンを表示するだけ" >&2
end

argparse n/dry-run M/major m/minor p/patch -- $argv; or begin
    usage
    exit 2
end

# メジャー・マイナー・パッチ・直接指定のうち、ちょうど 1 つ
set -l kinds
set -q _flag_M; and set -a kinds major
set -q _flag_m; and set -a kinds minor
set -q _flag_p; and set -a kinds patch
if test (math (count $kinds) + (count $argv)) -ne 1
    usage
    exit 2
end

cd (jj root); or exit 1

# 1. 作業コピーが空であること(他の変更をリリースに巻き込まない)
if test (jj diff --summary | count) -gt 0
    echo "error: 作業コピーに変更があります。先にコミットするか、退避してください" >&2
    exit 1
end

# 2. 新しいバージョンを決める
set -l old (tomlq -r .package.version Cargo.toml)
if not string match -qr '^\d+\.\d+\.\d+$' -- "$old"
    echo "error: Cargo.toml のバージョン($old)が x.y.z の形ではありません" >&2
    exit 1
end
set -l v (string split . $old)
set -l new $argv[1]
switch "$kinds"
    case major
        set new (math $v[1] + 1).0.0
    case minor
        set new $v[1].(math $v[2] + 1).0
    case patch
        set new $v[1].$v[2].(math $v[3] + 1)
end
if not string match -qr '^\d+\.\d+\.\d+$' -- "$new"
    echo "error: バージョン($new)は x.y.z の形で指定してください" >&2
    exit 2
end
set -l tag v$new
if test "$old" = "$new"
    echo "error: バージョンが $old のままです" >&2
    exit 1
end
if test (jj tag list $tag | count) -gt 0
    echo "error: タグ $tag は既にあります" >&2
    exit 1
end
echo "$old -> $new(タグ $tag)"
if set -q _flag_n
    exit 0
end

# 3. バージョンを上げる(Cargo.toml の最初の version だけ)。Cargo.lock は cargo が更新する
sed -i -E '0,/^version = ".*"/s//version = "'$new'"/' Cargo.toml; or exit 1
cargo check --quiet; or exit 1

# 4. CI と同じ検査
fish scripts/check.fish
or begin
    echo "error: 検査に失敗しました。作業コピーにバージョンの変更が残っています(戻すなら jj restore)" >&2
    exit 1
end

# 5. コミットして、push する前に確認する
jj commit -m "release: $new"; or exit 1
read -P "main とタグ $tag を push します。よろしいですか? [y/N] " ans
if not string match -qi y -- "$ans"
    echo "中止しました(コミットは残っています。戻すなら jj undo)"
    exit 1
end

# 6. main を進めて push、タグを打って push(タグは 1 つだけ送る。--force は付けない)
jj bookmark set main -r @-; and jj git push --bookmark main; or exit 1
jj tag set $tag -r @-; and git push origin refs/tags/$tag
