# Quiet tasks

How `kioku idle` finds the tasks that did not move and asks about them.

- `kioku idle` looks at the live tasks of work (`open`, `active` and `parked`; an idea and the parent of the ideas are
  never listed or asked about) of the drawer of the folder, of `--drawer`, or
  of every drawer but the personal one with `--all`, and lists those that did not move for more than `--days` days
  (a whole number from 1 to 3650, 14 by default; a day is 86400 seconds). A task moves with anything that happens to
  it (it is opened, taken, parked, noted, reopened, edited, handed over or moved) and with a memory saved in it. A
  question about it and a jot do not move it.
- A task is shown when it has no live question: there is none after its last move, or the last one is more than
  `--days` days old. The first line is `idle tasks: <count> in drawer <id>, quiet for more than <n> days` (`in every
  drawer` with `--all`), then a line `<id> | <state> | <title> | quiet <d> days` for each task, the quietest first,
  with ` | name <name>` after the title when the task has a short name, ` | drawer <id>` for `--all`, ` | held by <agent>` and ` | asked <m> days ago, no answer` when it comes back
  because nobody answered. After the tasks, once, comes the question: `Did this die? Close it: kioku close <id>
  --abandoned --reason <why>; or leave a note: kioku note <id> <text>`.
- Each task that is shown gets an event `asked` in its history, in the name of who ran the command, with a fixed
  text; `--no-mark` looks and writes nothing. `--limit <n>` (10 by default) shows that many; the tasks that did not
  fit are counted in the first line and the last line says `and <m> more: kioku idle ... --limit <n>` with the same
  options. A task that did not fit is not asked about.
- A worker only looks: with `--no-mark`. The personal drawer is looked at by any agent with `--drawer personal
  --no-mark`; asking about its tasks is for the owner and the agents the owner allowed. An agent tied to other
  drawers sees only its own. A folder that is no drawer, or an agent tied elsewhere, is told to give `--drawer`.
- The library takes the hour as an argument, so a test can ask for a day that has not come; the command gives it the
  hour of the database and has no option, variable or file to give it another one. The database keeps the question
  honest even when it is written to without the program: an event `asked` has only the text of the program, the
  date of the database and never the name of a worker, and for a task of the personal drawer only the name of who
  may write there.
