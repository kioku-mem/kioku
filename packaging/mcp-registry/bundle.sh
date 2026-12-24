#!/bin/sh
# Packs the server of one version for the MCP registry. It writes two files in <out>: kioku-<version>.mcpb, with the
# kioku-mcp of Linux x86_64, macOS and Windows taken from the archives of that version, and server.json, the entry of the
# registry, with the SHA-256 sum of that bundle. The same archives give the same bundle, byte for byte.
#
#   sh bundle.sh <version> <owner/name> <folder with the archives and checksums.txt> <out>
#
# It publishes nothing. It writes nothing and exits with 1 when a value has a character it does not expect, <out> is
# already there or an archive is not the one of checksums.txt.
set -eu

fail() {
    printf 'bundle: %s\n' "$*" >&2
    exit 1
}

[ "$#" -eq 4 ] || fail "usage: bundle.sh <version> <owner/name> <folder with the archives and checksums.txt> <out>"
version=$1
repository=$2
archives=$3
out=$4
here=$(dirname "$0")

case "$version" in
    '' | *[!0-9A-Za-z.+-]*) fail "the version '$version' holds a character that a version does not" ;;
esac
case "$repository" in
    */*/* | /* | */ | *[!0-9A-Za-z._/-]*) fail "the repository '$repository' is not owner/name" ;;
    */*) ;;
    *) fail "the repository '$repository' is not owner/name" ;;
esac
[ -r "$archives/checksums.txt" ] || fail "$archives/checksums.txt cannot be read"
[ ! -e "$out" ] || fail "$out is already there"

linux=kioku-linux-x86_64.tar.gz
macos=kioku-macos-universal.tar.gz
windows=kioku-windows-x86_64.zip
for name in "$linux" "$macos" "$windows"; do
    [ -r "$archives/$name" ] || fail "$archives/$name cannot be read"
    wanted=$(awk -v name="$name" '$2 == name || $2 == "*" name { print $1; exit }' "$archives/checksums.txt")
    found=$(sha256sum < "$archives/$name" | cut -d ' ' -f 1)
    [ "$wanted" = "$found" ] || fail "$name is not the one of checksums.txt"
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/linux" "$work/macos" "$work/windows" "$work/bundle/server" "$work/out"
tar -xzf "$archives/$linux" -C "$work/linux" kioku-mcp
tar -xzf "$archives/$macos" -C "$work/macos" kioku-mcp
unzip -q "$archives/$windows" kioku-mcp.exe -d "$work/windows"
cp "$work/linux/kioku-mcp" "$work/bundle/server/kioku-mcp-linux"
cp "$work/macos/kioku-mcp" "$work/bundle/server/kioku-mcp-darwin"
cp "$work/windows/kioku-mcp.exe" "$work/bundle/server/kioku-mcp-win32.exe"
cp "$here/../../LICENSE" "$work/bundle/LICENSE"

# fill <template> <sum of the bundle>
fill() {
    sed -e "s|{{VERSION}}|$version|g" -e "s|{{REPOSITORY}}|$repository|g" -e "s|{{SHA256_BUNDLE}}|$2|g" "$1"
}

fill "$here/manifest.json.in" '' > "$work/bundle/manifest.json"

# One mode and one time for every file, so that the sum depends on what the files say and on nothing else.
chmod 755 "$work/bundle/server/"*
chmod 644 "$work/bundle/LICENSE" "$work/bundle/manifest.json"
bundle="kioku-$version.mcpb"
(
    cd "$work/bundle"
    TZ=UTC
    export TZ
    find . -type f -exec touch -t 202001010000 {} +
    zip -q -X -D "../out/$bundle" manifest.json LICENSE \
        server/kioku-mcp-linux server/kioku-mcp-darwin server/kioku-mcp-win32.exe
)
sum=$(sha256sum < "$work/out/$bundle" | cut -d ' ' -f 1)
fill "$here/server.json.in" "$sum" > "$work/out/server.json"
mkdir "$out"
cp "$work/out/$bundle" "$work/out/server.json" "$out/"
printf '%s  %s\n' "$sum" "$bundle"
