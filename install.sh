#!/bin/sh
# Installs kioku and kioku-mcp from the newest release: it downloads the package of this system and checksums.txt,
# checks the sum of the package, and puts both programs in ~/.local/bin, or in the folder that KIOKU_INSTALL_DIR names.
# Then it runs `kioku setup`, which puts Kioku in every AI tool it finds and says what it did: one line is the whole
# install. It ends with the status of `kioku setup`.
#
#   curl -fsSL <address of this file> | sh
#
# KIOKU_DOWNLOAD_URL replaces the address the files are downloaded from (a folder that holds the package and
# checksums.txt); KIOKU_INSTALL_DIR replaces the folder the programs go to. With KIOKU_NO_SETUP set to anything, it only
# puts the programs and says the command that sets Kioku up.
set -eu

repository="kioku-mem/kioku"
base=${KIOKU_DOWNLOAD_URL:-https://github.com/$repository/releases/latest/download}
target=${KIOKU_INSTALL_DIR:-${HOME:?HOME is not set}/.local/bin}

say() {
    printf 'kioku install: %s\n' "$*"
}

fail() {
    printf 'kioku install: %s\n' "$*" >&2
    exit 1
}

system=$(uname -s)
machine=$(uname -m)
case "$system/$machine" in
    Darwin/*) package=kioku-macos-universal.tar.gz ;;
    Linux/x86_64 | Linux/amd64) package=kioku-linux-x86_64.tar.gz ;;
    Linux/aarch64 | Linux/arm64) package=kioku-linux-aarch64.tar.gz ;;
    *) fail "there is no package for $system on $machine: Kioku is built for macOS and for Linux on x86_64 and aarch64" ;;
esac

if command -v curl > /dev/null 2>&1; then
    download() { curl -fsSL -o "$2" "$1"; }
elif command -v wget > /dev/null 2>&1; then
    download() { wget -q -O "$2" "$1"; }
else
    fail "curl or wget is needed to download the package"
fi

if command -v sha256sum > /dev/null 2>&1; then
    sum() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum > /dev/null 2>&1; then
    sum() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
    fail "sha256sum or shasum is needed to check the package"
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/kioku-install.XXXXXX")
trap 'rm -rf "$work" "$target/.kioku.new" "$target/.kioku-mcp.new"' EXIT
trap 'exit 1' HUP INT TERM

say "downloading $package from $base"
download "$base/$package" "$work/$package" || fail "the download of $base/$package failed"
download "$base/checksums.txt" "$work/checksums.txt" || fail "the download of $base/checksums.txt failed"

expected=$(awk -v name="$package" '$2 == name || $2 == "*" name { print $1; exit }' "$work/checksums.txt")
[ -n "$expected" ] || fail "checksums.txt has no sum for $package; nothing was installed"
actual=$(sum "$work/$package")
[ "$actual" = "$expected" ] || fail "the sum of $package is not the one in checksums.txt; nothing was installed"

mkdir "$work/unpacked"
tar -xzf "$work/$package" -C "$work/unpacked" || fail "$package cannot be unpacked; nothing was installed"
for program in kioku kioku-mcp; do
    [ -f "$work/unpacked/$program" ] || fail "$package holds no $program; nothing was installed"
done

mkdir -p "$target" || fail "the folder $target cannot be made"
for program in kioku kioku-mcp; do
    cp "$work/unpacked/$program" "$target/.$program.new" || fail "$target cannot be written"
    chmod 755 "$target/.$program.new"
done
for program in kioku kioku-mcp; do
    mv -f "$target/.$program.new" "$target/$program"
done
say "installed kioku and kioku-mcp in $target"

case ":${PATH:-}:" in
    *":$target:"*) kioku=kioku ;;
    *) kioku="$target/kioku" ;;
esac

if [ -n "${KIOKU_NO_SETUP:-}" ]; then
    [ "$kioku" = kioku ] || say "$target is not in PATH; add it there, or call the programs by their full path"
    say "next, to put Kioku in your AI tools: $kioku setup"
    exit 0
fi

# `kioku setup` asks nothing. Its input is closed all the same, so that it cannot take the rest of this script when the
# script comes through a pipe, and it runs from the home folder, where the memory goes, so that the folder the line was
# pasted in does not count.
printf '\n'
status=0
(cd "${HOME:-.}" && "$target/kioku" setup < /dev/null) || status=$?
if [ "$kioku" != kioku ]; then
    printf '\n'
    say "$target is not in PATH; add it there, or write $kioku where the text says kioku"
fi
exit "$status"
