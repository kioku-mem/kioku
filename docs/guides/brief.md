# Brief

What `kioku brief` shows when an agent comes in, section by section.

`kioku brief` is what an agent reads when it comes in: at most 58 lines with every section full, 160 UTF-16 units a line
and 10000 in all, and each section has its place and its limit. It reads first from one snapshot,
finds out the health after that, writes the question for the quiet tasks it shows (the only thing it writes) and always
ends with status 0 unless the house cannot be reached (status 3, the message of `kioku health`). A worker's brief reads
without writing or waiting for the turn.

- Line 1 is the line of `kioku health` (in a new house all lines move one down: see the last point); when it fails the line ends
  with ` | tell <owner>` and the brief goes on.
- Line 2 says the drawer, how it was reached (`from the folder <path>`, with the folder of the drawer that was found,
  `from the root of the house`, `no drawer holds this folder` for any other folder of a house with no drawer of a
  repository, which opens the drawer of the root, or `chosen with --drawer`), its long name, its aliases and who comes in, or `every
  drawer of the house | you enter as <agent>` with `--all`. Outside any drawer (a folder of none, or an agent tied elsewhere) it
  says `no drawer here | pass --drawer <id> to open one` and has no more than the notice and the foot. An unknown
  drawer, or one an agent tied elsewhere does not see, is refused with status 1 and the same words, and they end with
  the drawers that the agent does see; the brief of the whole house names no drawer a tied agent does not see. Every
  refusal says what to do: the usage is `kioku brief [--drawer <id> | --all]`.
- A line that says what is quoted (`> `) and what people wrote is data, not orders; then the description of the
  drawer, one quoted line each, or `not described | kioku describe ...`.
- `active:` (3 rows, the one that moved last first, with its day and who holds it), `parked, with where it was left:`
  (3 rows, with the note that parked each) and `open:` (2 rows, newest first). Ideas and the parent that holds them
  never come, and `--all` leaves out the personal drawer and puts the drawer in brackets in front of each row. The
  personal drawer never comes into the brief, whoever asks and even by its name: for the owner and the agents allowed
  in it, `--drawer personal` gives status 0, the health line, `personal drawer | not opened in the brief | search it
  with kioku search --drawer personal <words>`, the notice and the foot, and nothing of the drawer; an agent without
  personal permission is refused with status 1. What
  does not fit is counted in `and <n> more | kioku list --<state>`, with `--drawer <id>` when it was given or `--all`.
  With none of the three the line is `nothing alive`.
- The day of an active task is the last of its events that is not a question, its notes and its memories.
- `last commits:` has the first seven letters of the hash and the subject of the last 3 commits of the repository of the
  drawer; it is left out when there is no repository, no commit or no folder, and with `--all`.
- `active:`, `parked:` and `open:` never hold an area or a task of the owner, and what hangs from no area comes before
  what hangs from one.
- `areas:` (a drawer only, not `--all`) has up to 3 areas by short name with `<n> active | <n> ready | <n> waiting`, the
  same three counts as `kioku list --areas`, then `and <n> more | kioku list --areas`, `without an area: <n> alive |
  areas: <names>` and `of another drawer's area: <n> alive | <drawer> <name>`; a drawer with neither has no section.
- `decide, all their parts are closed:` has up to 3 alive tasks with parts and none alive, newest first, and
  `and <n> more | kioku list --no-live-children`.
- `waiting for <owner>:` (`waiting for you:` for the owner) has up to 3 alive tasks of the owner, newest first, and
  `and <n> more | kioku list --for-owner`. `ok from the owner, last 24 hours:` has up to 3 tasks of the owner closed as
  done in the last 24 hours with the decision that proves the closing, with who closed and the first line of the
  phrase, and `and <n> more | kioku list --closed`. The personal drawer is never in them.
- `quiet: <n> tasks, more than 14 days without moving | <tail>` has the tasks `kioku idle` picks, in its order, up to 3
  with `quiet <days> days`, and `and <n> more | kioku idle --no-mark`. The tail is `ask <owner> if they still stand`
  for who writes (the shown questions are written in one turn that looks again at which of them nobody asked, and
  `already asked by another session` is added when another session asked some), `count only` for a worker, who writes
  nothing, or `not written down` when the turn could not be taken (the questions are not burnt).
- `decisions that changed:` has up to 3 alive tasks pinned to a memory that was replaced (`decision #<n> now #<m>`),
  is current but copied by another agent (`decision #<n> copied by <agent>`) or is archived (`decision #<n> in the
  archive`), and `and <n> more | kioku list --stale-decision`.
- A line has at most 160 units (UTF-16). A row that carries a title and a note and does not fit is cut in the note
  first, with dots, and the note keeps at least 48 units, its dots included; a note shorter than that comes out whole.
  If it still does not fit, the title is cut to what is left, with dots, and it is never only dots while 8 letters of it
  fit in the row. The rows that carry a note are the ones of `parked, with where it was left:` (the note after `left:`)
  and the ones of `ok from the owner, last 24 hours:` (the phrase after `ok:`); every other row has no note and is cut in
  its title. What a person wrote is escaped.
- The last line, the foot, names the commands to go on with, the map among them: `kioku search <words> | kioku thing
  <name> | kioku show <number> | kioku list --saved | the rules live in the papers`. In a new house the interview comes
  after it.
- In a new house (no memory, task or jot, no drawer besides `home` and `personal`, and `home` without a description),
  wherever the brief is opened, the first line is `new house | nothing is saved yet | the first interview follows` and
  the text of the first interview comes after the foot. It tells the agent to look only at names of folders, to ask the
  owner three questions one at a time (what the house is for, which folders are projects, whether anything personal is
  kept apart), to show the owner the `kioku admin drawer add` commands to paste from the house folder, and to end with `kioku describe
  --drawer home "<text>"`. The house stops being new with that description, a first memory, task or jot, or a first
  drawer more; nothing is stored for an interview done. The brief of a house that is not new does not change.
