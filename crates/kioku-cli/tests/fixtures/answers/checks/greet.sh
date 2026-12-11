#!/bin/sh
# A made-up check: it reads one word on its input and says it back with the line of the filled file that says who to greet. It uses only what the shell has, because the PATH of the tests holds the made-up tools alone.
read -r word
while IFS= read -r line; do
  case $line in
    Greet*) echo "$word: $line" ;;
  esac
done < "$1"
