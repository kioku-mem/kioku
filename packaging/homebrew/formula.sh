#!/bin/sh
# Writes the Homebrew formula of one version to standard output: kioku.rb.in of this folder, with the version, the
# repository on GitHub and the SHA-256 sum of each package, read from the checksums.txt of that version.
#
#   sh formula.sh <version> <owner/name> <checksums.txt>
#
# It writes nothing and exits with 1 when a value has a character it does not expect or a package has no sum.
set -eu

fail() {
    printf 'formula: %s\n' "$*" >&2
    exit 1
}

[ "$#" -eq 3 ] || fail "usage: formula.sh <version> <owner/name> <checksums.txt>"
version=$1
repository=$2
sums=$3
template="$(dirname "$0")/kioku.rb.in"

case "$version" in
    '' | *[!0-9A-Za-z.+-]*) fail "the version '$version' holds a character that a version does not" ;;
esac
case "$repository" in
    */*/* | /* | */ | *[!0-9A-Za-z._/-]*) fail "the repository '$repository' is not owner/name" ;;
    */*) ;;
    *) fail "the repository '$repository' is not owner/name" ;;
esac
[ -r "$sums" ] || fail "$sums cannot be read"

# The sum of the package $1 in checksums.txt: 64 hexadecimal digits, or the end of the script.
sum() {
    found=$(awk -v name="$1" '$2 == name || $2 == "*" name { print $1; exit }' "$sums")
    case "$found" in
        *[!0-9a-f]*) fail "$sums has no sum for $1" ;;
    esac
    [ "${#found}" -eq 64 ] || fail "$sums has no sum for $1"
    printf '%s' "$found"
}

macos=$(sum kioku-macos-universal.tar.gz)
x86_64=$(sum kioku-linux-x86_64.tar.gz)
aarch64=$(sum kioku-linux-aarch64.tar.gz)

sed -e "s|{{VERSION}}|$version|g" \
    -e "s|{{REPOSITORY}}|$repository|g" \
    -e "s|{{SHA256_MACOS_UNIVERSAL}}|$macos|g" \
    -e "s|{{SHA256_LINUX_X86_64}}|$x86_64|g" \
    -e "s|{{SHA256_LINUX_AARCH64}}|$aarch64|g" \
    "$template"
