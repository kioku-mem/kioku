#!/bin/sh
# Installs kioku and kioku-mcp from the newest release: it downloads the package of this system and checksums.txt,
# checks the sum of the package, and puts both programs in ~/.local/bin, or in the folder that KIOKU_INSTALL_DIR names.
# Then it runs `kioku setup`, which puts Kioku in every AI tool it finds and says what it did: one line is the whole
# install. It ends with the status of `kioku setup`.
#
#   curl -fsSL <address of this file> | sh
#
# When the folder of the programs is not in PATH, it adds three lines to the profile of the shell that SHELL names, so
# that the terminals that open next find kioku: the line that puts the folder in PATH, between `# kioku-managed begin`
# and `# kioku-managed end`. The profile is ~/.zshrc for zsh ($ZDOTDIR/.zshrc when ZDOTDIR is set), ~/.bashrc for bash
# on Linux, ~/.bash_profile for bash on a Mac (or the ~/.bash_login or ~/.profile that bash reads there instead), and
# ~/.config/fish/conf.d/kioku.fish for fish. To take them away, delete the three lines, or that file of fish. A profile
# that already has the marks is not written again. Another shell, a profile that cannot be written, or one whose marks
# put another folder in PATH gets nothing: the last line then says that the folder is not in PATH.
#
# KIOKU_DOWNLOAD_URL replaces the address the files are downloaded from (a folder that holds the package and
# checksums.txt); KIOKU_INSTALL_DIR replaces the folder the programs go to. With KIOKU_NO_SETUP set to anything, it only
# puts the programs and says the command that sets Kioku up. With KIOKU_NO_PATH set to anything, it leaves the profile
# of the shell as it is.
set -eu

repository="kioku-mem/kioku"
base=${KIOKU_DOWNLOAD_URL:-https://github.com/$repository/releases/latest/download}
home_dir=${HOME:-}
while [ "${home_dir%/}" != "$home_dir" ] && [ "$home_dir" != "/" ]; do
    home_dir=${home_dir%/}
done
if [ -n "${KIOKU_INSTALL_DIR:-}" ]; then
    target=$KIOKU_INSTALL_DIR
else
    : "${HOME:?HOME is not set}"
    if [ "$home_dir" = "/" ]; then
        target="/.local/bin"
    else
        target="${home_dir}/.local/bin"
    fi
fi
while [ "${target%/}" != "$target" ] && [ "$target" != "/" ]; do
    target=${target%/}
done
relative_target=0
case "$target" in
    /*) ;;
    *)
        relative_target=1
        target="$(pwd)/$target"
        ;;
esac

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
    Darwin/*) fail "this release ships packages for Linux on x86_64 and aarch64; macOS has no package yet" ;;
    Linux/x86_64 | Linux/amd64) package=kioku-linux-x86_64.tar.gz ;;
    Linux/aarch64 | Linux/arm64) package=kioku-linux-aarch64.tar.gz ;;
    *) fail "there is no package for $system on $machine: this release ships packages for Linux on x86_64 and aarch64" ;;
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
if [ "$relative_target" -eq 1 ]; then
    target=$(cd "$target" && pwd)
fi
for program in kioku kioku-mcp; do
    cp "$work/unpacked/$program" "$target/.$program.new" || fail "$target cannot be written"
    chmod 755 "$target/.$program.new"
done
for program in kioku kioku-mcp; do
    mv -f "$target/.$program.new" "$target/$program"
done
say "installed kioku and kioku-mcp in $target"

in_path=0
case ":${PATH:-}:" in
    *":$target:"*)
        in_path=1
        kioku=kioku
        ;;
    *) kioku="$target/kioku" ;;
esac

found=$(command -v kioku 2> /dev/null || true)
if [ -n "$found" ] && [ "$found" != "$target/kioku" ]; then
    found_dir=$(cd "${found%/*}" 2> /dev/null && pwd || true)
    target_dir=$(cd "$target" 2> /dev/null && pwd || true)
    if [ -z "$found_dir" ] || [ "$found_dir" != "$target_dir" ]; then
        say "another kioku comes first in PATH ($found), so kioku runs that one instead of $target/kioku"
        kioku="$target/kioku"
    fi
fi

# Follows a symlink (up to 16 hops) without relying on GNU-only `readlink -f`.
resolve_link() {
    cur=$1
    hops=0
    while [ -L "$cur" ] && [ "$hops" -lt 16 ]; do
        dest=$(readlink "$cur" 2> /dev/null || true)
        [ -n "$dest" ] || break
        case "$dest" in
            /*) cur=$dest ;;
            *) cur="${cur%/*}/$dest" ;;
        esac
        hops=$((hops + 1))
    done
    case "$cur" in
        */*) dir=${cur%/*}; base=${cur##*/} ;;
        *) dir="."; base=$cur ;;
    esac
    [ -n "$dir" ] || dir="/"
    if resolved_dir=$(cd "$dir" 2> /dev/null && pwd -P); then
        if [ "$resolved_dir" = "/" ]; then
            printf '/%s\n' "$base"
        else
            printf '%s/%s\n' "$resolved_dir" "$base"
        fi
    else
        printf '%s\n' "$cur"
    fi
}

# Puts the folder of the programs in PATH for the terminals that open next: one line between the marks of Kioku in the
# profile of the shell that SHELL names. It returns 1, and writes nothing, when KIOKU_NO_PATH is set, when HOME is not,
# when the shell is not zsh, bash or fish, when the profile is there but is not a plain file that can be read, when its
# marks put another folder in PATH, when the profile cannot be written, and when the folder has a character that the line
# would have to escape.
put_in_path() {
    [ -z "${KIOKU_NO_PATH:-}" ] && [ -n "${home_dir:-}" ] || return 1
    case "$target" in
        "$home_dir"/*) rest=${target#"$home_dir"/} folder="\$HOME/${target#"$home_dir"/}" ;;
        *) rest=$target folder=$target ;;
    esac
    nl=$(printf '\n_')
    nl=${nl%_}
    case "$rest" in
        *[\"\$\\\`]* | *"$nl"* | *[[:cntrl:]]*) return 1 ;;
    esac
    shell=${SHELL:-}
    case "${shell##*/}" in
        zsh) profile=${ZDOTDIR:-$home_dir}/.zshrc ;;
        bash)
            # The terminal of a Mac starts bash as a login shell, which reads the first of these three that it finds.
            profile=$home_dir/.bashrc
            if [ "$system" = Darwin ]; then
                profile=$home_dir/.bash_profile
                for login in .bash_profile .bash_login .profile; do
                    if [ -e "$home_dir/$login" ]; then
                        profile=$home_dir/$login
                        break
                    fi
                done
            fi
            ;;
        fish) profile=${XDG_CONFIG_HOME:-$home_dir/.config}/fish/conf.d/kioku.fish ;;
        *) return 1 ;;
    esac
    if [ "${shell##*/}" = fish ]; then
        line="set -gx PATH \"$folder\" \$PATH"
    else
        line="export PATH=\"$folder:\$PATH\""
    fi
    if [ -e "$profile" ] || [ -L "$profile" ]; then
        [ -f "$profile" ] && [ -r "$profile" ] || return 1
        if grep -F -x -q '# kioku-managed begin' "$profile"; then
            if grep -F -x -q "$line" "$profile"; then
                say "$profile already puts $target in PATH"
                return 0
            fi
            say "$profile has the lines of Kioku for another folder, and they are left as they are"
            return 1
        fi
    else
        mkdir -p "${profile%/*}" 2> /dev/null || return 1
    fi
    (printf '\n# kioku-managed begin\n%s\n# kioku-managed end\n' "$line" >> "$profile") 2> /dev/null || return 1
    if [ -L "$profile" ]; then
        link_target=$(resolve_link "$profile" || true)
        [ -n "$link_target" ] && say "$profile is a link to $link_target"
    fi
    say "$profile now puts $target in PATH"
}

# Says how to reach kioku when its folder is not in PATH: in a new terminal when the profile puts it there, and in this
# one the way that $1 says.
out_of_path() {
    if put_in_path; then
        say "open a new terminal and kioku works there; in this one, $1"
    else
        say "$target is not in PATH; add it there, or $1"
    fi
}

if [ -n "${KIOKU_NO_SETUP:-}" ]; then
    [ "$in_path" -eq 1 ] || out_of_path "call the programs by their full path"
    say "next, to put Kioku in your AI tools: $kioku setup"
    exit 0
fi

# `kioku setup` asks nothing. Its input is closed all the same, so that it cannot take the rest of this script when the
# script comes through a pipe, and it runs from the home folder, where the memory goes, so that the folder the line was
# pasted in does not count.
printf '\n'
status=0
(cd "${HOME:-.}" && "$target/kioku" setup < /dev/null) || status=$?
if [ "$in_path" -eq 0 ]; then
    printf '\n'
    out_of_path "write $kioku where the text says kioku"
fi
exit "$status"
