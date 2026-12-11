#!/bin/sh
# A made-up requirement that is missing until it is put.
# Use: sh missing.sh check <folder> [words...] | sh missing.sh put <folder> [words...]
# Each call adds a line to <folder>/calls; put writes its words to <folder>/put-mark, which is what check looks for.
set -eu
what=$1
dir=$2
shift 2
echo "$what" >> "$dir/calls"
case $what in
  check) [ -f "$dir/put-mark" ] ;;
  put)
    echo "putting the made-up tool"
    echo "a line on the errors" >&2
    printf '%s\n' "$@" > "$dir/put-mark"
    ;;
  *) exit 2 ;;
esac
