#!/bin/sh
# A made-up requirement that puts the program of a tool where its own installer would: <home>/.opencode/bin/opencode.
# Use: sh agent.sh check <home> | sh agent.sh put <home>
set -eu
# The tests run the program with a PATH of made-up tools only.
PATH=/usr/bin:/bin
export PATH
program=$2/.opencode/bin/opencode
case $1 in
  check) [ -x "$program" ] ;;
  put)
    mkdir -p "$(dirname "$program")"
    printf '#!/bin/sh\n[ "$1" = --version ] && { echo "opencode v2.4.4"; exit 0; }\necho started > "$HOME/started"\n' > "$program"
    chmod 755 "$program"
    echo "the made-up opencode is in $program"
    ;;
  *) exit 2 ;;
esac
