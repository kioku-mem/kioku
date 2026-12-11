#!/bin/sh
# A made-up requirement that is missing and cannot be put: its check fails, and so does putting it.
# Use: sh refuses.sh check | sh refuses.sh put
case $1 in
  put) echo "the made-up tool cannot be put here"; exit 1 ;;
  *) exit 1 ;;
esac
