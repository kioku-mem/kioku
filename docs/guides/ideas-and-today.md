# Ideas and what was touched today

How an idea is written down in passing, and how to list what moved today.

An idea is a thought written down in passing, with `kioku open --idea "<text>"`. The text is the title of its task and,
without `--why`, its reason. The answer is the line `opened <id> | drawer <drawer> | parked | idea`.

- An idea is born open like any task; in the same write the one who opened it takes it and parks it with the note
  `idea`, so its history says `opened`, `taken` and `parked | idea`, and the idea stays in the hands of who wrote it:
  another agent does not take it or close it, but may leave a note. It is found by `kioku search` and is closed and
  reopened like any task; a reopened idea is open and held by nobody.
- It hangs from a task called `Ideas of <drawer>`, made by the first idea of a drawer and used by all the others,
  whoever writes them. That task is open and nobody holds it. Three agents that write the first idea of a drawer at
  once leave one. If it is closed, the next idea makes another.
- The database marks a task with a number in the column `idea`: 0 a task of work, 1 an idea, 2 the parent of the
  ideas. The mark is written when the task is born and never changes, not even by writing in the database by hand.
- An idea is not work: `kioku list`, with any filter or with `--all`, leaves out the ideas and their parent, and the
  parent is not found by `kioku search`. `kioku list --ideas` lists only the ideas, with `--open`, `--active`,
  `--parked`, `--closed`, `--by`, `--drawer`, `--all` and `--limit`, and says `none` and how to write one when there
  is none.
- An idea does not take the place of the active task of an agent in a drawer: taking an idea parks nothing, and
  taking a task parks the task in progress but not an idea in progress. The database says the same: the rule of one
  active task leaves out the ideas on both sides.
- The same idea (the same words, in the same drawer) is not alive twice: the refusal says `same` and names the one
  that is. Ideas that are only alike go through. An idea, a task of work and the parent of the ideas keep their own
  company: a task that has the words of an idea, or is called `Ideas of <drawer>`, is a task, and an idea is not
  stopped by a task.
- An idea does not mix with `--parent`, `--debt`, `--new`, a title or a second `--idea`; the refusal is exit status 2
  and names `--idea`. The drawer and who may write follow `kioku open`.

`kioku list --today` lists the tasks touched today in the drawer where it runs (or in every drawer with `--all`, or
the one named with `--drawer`), under the line `drawer <id>: tasks touched today`. A task is touched today when it
has a fact of today (opened, taken, parked, noted, closed, reopened or moved) or a memory saved in it today. Jots,
`show` and `history` do not count. Each line says its state, the closed ones come last, and ideas and the parent of
the ideas are left out. It goes alone or with `--drawer`, `--all`, `--limit` and `--parents`; any other filter exits
with 2.
Today is the day of the clock in UTC, whatever the time zone of the process. When nothing was touched it says
`none touched today`.

`kioku list --parents` says the parent of each task of a list, so that a reader can draw the tree from one command.
It adds to the line of each task that has a parent the field `child of <id>`, with the id of its direct parent; the
line of a task with no parent has no such field. The field is always the third of the line, right after the state
(`<id> | <state> | child of <parent id> | <title> | ...`), in every form that lists tasks. The parent is told
whatever its state, its drawer or its kind: a closed task, a task of another drawer and an area are parents like any
other, and an idea says the parent of the ideas of its drawer, which no list shows. It is the parent that
`kioku show <task>` tells in its `parent:` line to the same caller, and a task that the caller may not see is not
listed. It goes with every form of `kioku list` that lists tasks (the plain list, `--open`, `--active`, `--parked`,
`--closed`, `--by`, `--ready`, `--ideas`, `--today`, `--for-owner`, `--no-live-children`, `--stale-decision` and
`--old-decision`), with `--drawer`, `--all` and `--limit`, and in any place among the other options. With `--saved`,
`--areas` or `--drawers` it exits with 2 and says so. No other command takes it: with any of them it exits with 2.
Without the option the output is what it was. The line that counts the tasks that did not fit repeats it in the
command it gives: `<n> more; show more with --parents --limit <n>`. It writes nothing, and a worker may run it. The
program for assistants runs it as any other command: `{"args": ["list", "--parents"]}`.

`kioku list --saved` lists memories, not tasks, and answers "where did we leave off": the current memories of a place,
the newest first by the day they were saved and, on the same day, the greater number first. A replaced or archived
memory is not listed. The place is the one of `kioku search`: the drawer of the folder where it runs, the one named
with `--drawer`, or every drawer but `personal` and `system` with `--all`; `personal` comes out only with
`--drawer personal` for the owner and the agents allowed in it; outside a drawer and with no option it exits with 1 and names `--drawer`
and `--all`. A memory that the caller may not see, because the caller is tied to other drawers, is neither listed nor
counted. `--since <YYYY-MM-DD>` keeps the memories saved on that day or later; the day is the one of the clock in UTC,
as in `--today`. A day that is not written as four digits, two and two, or is not a day of the calendar, exits with 2
and gives an example; a day that has not come yet answers `none`.

- The first line says what is listed and where, `drawer <id>: current memories, newest first` (or `every drawer except
  personal and system: ...`), and with `--since` the day, `current memories saved since <day>, newest first`.
- Each memory is one line in the form of the line of a memory in `kioku search` (`#<number> | <type> | <whose> | <day> |
  drawer <id> | task <id> | <title>`, the task only when the memory lives in one) and nothing of its body. The title is
  escaped as in `kioku search`. When there is none the second line is `none; look in every drawer with --all` (`none`
  with `--all`).
- Thirty memories come by default, as in the other lists, and `--limit` changes it as it does there. When there are
  more, the last line says how many and gives the order that shows them, with the options it was asked with:
  `<n> more; show more with: kioku list --saved --drawer <id> [--since <day>] --limit <total>` (`--all` in place of
  `--drawer <id>` when every drawer was listed).
- It goes alone or with `--since`, `--drawer`, `--all` and `--limit`; any other filter of `kioku list`, `--parents`
  included, exits with 2 and says so, and `--since` without `--saved` exits with 2. It writes nothing, and a worker may run it. The foot of
  `kioku brief` names it.
