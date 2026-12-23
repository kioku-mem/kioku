# What a refusal says

What every refusal of the program says and keeps.

- A refusal says its cause and what to do instead, and keeps nothing written. A message that gets a way added keeps
  every word it had: taking a closed task names `kioku reopen` and `kioku open --parent`; saving into a task that does
  not exist names `kioku list`, `kioku search` and a loose `kioku save --drawer <id> --kind <kind>`; replacing a memory
  that was replaced names the one that counts today and `kioku supersede <number>`; a drawer that does not exist lists
  the drawers the agent sees.
- The database says the way too when it is written to without the program: parking a task that is not active names
  `kioku take`; changing by hand who holds a task names `kioku edit <task> --for <agent>`; changing its state names
  `kioku take`, `park`, `close` and `reopen`; replacing a memory that was replaced names the memory that replaced it and
  `kioku supersede`; changing or deleting a memory names `kioku supersede`; deleting a task names `kioku close`.
- The reader of the command line, which is the same for every command, says the way after its own line, in lines that
  start with `hint: `. The lines of the way are fixed text that repeats nothing of what was typed. An option that no
  command knows (`--bogus`, `-x`) says where the usage is read (a command that lacks a word it needs says its usage
  line) and that `--` ends the options. An option that lost its value says how to give it, as in `--drawer <value>` or
  `--drawer=<value>`. An option that takes no value and got one (`--all=1`) says that it takes none and that it is
  written alone. The options that carry the number of a memory (`--proof`, `--decision`, `--merge`) say both things,
  the way to give a value and the hint about `#`. The exit status is 2 and nothing is written.
- A number written with `#` in a terminal never arrives, because `#` starts a comment and the rest of the line is lost.
  Where a command then lacks a number (`show`, `history`, `adopt`, `pin`, `link`, `supersede` and the options `--proof`,
  `--decision` and `--merge`) it exits with 2, says that `#` starts a comment and shows the command written without it.
  Where something else is missing, or the number is there and wrong, there is no hint. Between quotes the number
  arrives whole and works.
- The database refuses a row of an event or of a memory written by hand with a date that is not the one of the
  database. The program never writes a date, so what it writes carries the date of the database and is not touched. The
  rules are `event_dated_by_database` and `memory_dated_by_database`; the question of a quiet task keeps its own rule.
  Whoever rebuilds the table of events or of memories creates them again after copying the rows, and a test that needs
  old dates drops them before it writes.
- `kioku sync import` refuses, with status 1 and nothing written, a package that is empty, cut or damaged, of another
  format, of this same node (it names `kioku sync new-node`), of a house of another owner, or that starts after what the
  house has received from that node (it names the cursor to export from). It also refuses a row whose key is not the one
  of what it says, a global id without its dash, a drawer description over its limits, and what a worker of this house
  cannot do. `kioku sync peer` says what the other machine
  said when it fails there. `kioku sync` refuses an agent that may not use every drawer.
