# Tasks

What a task is, the steps of its cycle and what each command of a task answers.

A task has a drawer, a title, the reason it exists (`--why`, required), a state (`open`, `active`, `parked`,
`closed`) and, when closed, a result (`done` or `abandoned`), a reason and a proof. Its id is the id of its drawer, a
dash and four letters or digits (`app-k3f9`). A child task lives in the drawer of its parent; a debt is a child that
records what its parent left owing.

- A task is born open, with nobody holding it. The state and who holds it change only through a step (`take`,
  `park`, `close`, `reopen`) or a handover: the database checks each one and applies it, so a hand-written
  `UPDATE` of the state, the holder or the drawer is refused, and so is deleting a task, a step or a note. The title,
  the reason, the description and the name change only through an edit, which the database also checks.
- The language of the house is a setting that only the owner reads and changes (`kioku admin language`): `none`,
  `spanish` or `english`, and a house is born with `none`. Changing it rewrites nothing that is stored and leaves no
  event: it is read each time two texts are compared. Without a language a word is a run of letters and digits,
  lowercased and without accents. With one, a word is the run lowercased and with its marks, a word that the
  language does not count (the empty words, such as `the` or `de`) is dropped, and the rest is reduced to its stem by
  the Snowball algorithm of the language, so `printers` and `printing` are `printer` and `print`. The likeness of two
  texts is the words they share over the words of the shorter one; a text with no word is like nothing. The database
  keeps the setting as a word of 1 to 32 lowercase letters and refuses to lose it; it cannot know which languages the
  program has, so a word that the program does not know, put there by hand, makes the doors refuse and name
  `kioku admin language`.
- The door of `open`: two titles are the same when they have the same words, in any order (by the language of the
  house); they are alike when they share more than half of the words of the shorter one. A live task of the same drawer
  that is the same, in the same place of the tree (the same parent, or one of the two has none), is never opened twice,
  not even with `--new`. Alike ones stop the opening with up to five lines and the ways forward (`kioku take`,
  `--parent`, `--new`). Reopening a task and editing a title use the same door. The database compares the title without
  capitals and extra spaces; it has no stems, so the program does the whole comparison in the same write. Two that open
  the same task at once leave one.
- An agent holds one active task in each drawer: taking another parks the previous one with the note `took <id>`.
  The program writes that note, so it does not say where the task was left. Where a note is shown as the place a parked
  task was left (the `left:` of the parked rows of `kioku brief`, the `note:` of the lines of every form of `kioku list`
  and of `kioku list --drawers`, the tasks that `kioku search` finds, and what `kioku take` says when it takes the task
  again) a note that is exactly `took ` and the id of a task is left out: the newest note that a person wrote in the task,
  a `kioku note` or the note of a `kioku park`, of any time, comes in its place, and when there is none the place says
  `parked by a take` (in a row, without `left:` or `note:` before it). The form is the only mark, so a note that somebody
  typed by hand in that same form is treated the same. `kioku show` and `kioku history` still tell everything, that note
  included.
  The task another agent holds is not taken, parked or closed by anyone else; leave a note or open a task under it.
- Parking needs a note. A note is signed by who writes it. A worker reads (`list`, `show`, `history`) and writes
  nothing here; it leaves a jot.
- A proof is read by its form: 7 to 64 hexadecimal digits is a `commit`, up to 18 digits (with or without `#`) is a
  `memory` the closer can see, and a file that exists is a `path`, kept absolute. Commit proofs on `--done` are checked
  against git (see below); memories and file paths are checked only for existence and visibility.
- A task with live children is not closed. With `--abandoned`, `--close-children` closes all the live descendants as
  abandoned (nothing is touched when another agent holds one) and `--children-to <task>` passes the live children to
  another live task of the same drawer.
- Closing a task, as done or as abandoned, alone or with others, puts away what was of use only while it was being done:
  its current memories of kind `task` are archived and its unverified jots are discarded in the name of who closes it.
  Its decisions, lessons and knowledge stay current. A memory of kind `task` stays too while it is pinned to a paper or
  is the decision of another task that is not closed; it is archived when that other task closes. Parking puts nothing
  away. What was archived is read with `kioku show <task> --all` and found with `kioku search --archived`.
- What is saved in a task after it is closed stays current. `kioku admin archive-closed` says, drawer by drawer, how many
  memories and jots the closed tasks left, and writes nothing; with `--apply` the owner archives and discards them by the
  same rule, in one transaction. A second time there is nothing to do.
- Only the agent who closed a task reopens it, with a reason. Reopening leaves it open and without a holder, and its
  closing and its old parking note stop showing; the history keeps them. What the closing archived or discarded stays so.
- `kioku edit` changes only the fields it is given and leaves the others. A reason is required, and so is
  something to change; what the task already says is no change (exit 1, `already`); a blank title or reason is a
  badly written command (exit 2). A title that another live task has, by the rule of `open`, is refused with the id of
  the other; the title of a closed task is free, and a task and its children do not count against each other. The
  answer is `edited <id> | <fields>` with the fields that changed in the order title, why, description, name, then
  what each said before and says now (cut at 300 letters; the history keeps it whole) and the way to the history.
  The history gains an `edited` line with who, the whole text from before and from after of each field that
  changed, and the reason. Searching follows the new title and reason at once and forgets the old ones.
- A task that nobody holds is edited by any agent that may write in its drawer; one that an agent holds, in progress or
  parked, only by that agent (another one is told who holds it and that `kioku note` is the way); a closed one never
  (`kioku reopen` is the way); a worker never (`kioku jot`). In the personal drawer, only the owner and the agents
  the owner allowed.
- The short name has at most 32 letters, counted as letters and not as bytes. `kioku show` tells it as `name: <name>`
  and `kioku list` and `kioku search` after the title as `| name <name>`; a task without one has the lines it had.
  `--name` sets or changes it, `--no-name` takes it away (a blank name is refused and says so), always with a reason.
  The description has at most 600 letters, what a body shows of itself, so showing a task stays of fixed size; `show`
  tells it as `description: <text>` and a longer one is refused (exit 2): keep the long text in a file or a memory and
  name it. A description cannot be taken away yet.
- `kioku edit <task> --for <agent> --reason <why>` hands the task over without closing it or opening another: the id,
  the children, the memories and the jots stay. The task comes parked and held by the receiver, with a parking note
  `handed from <whose> to <receiver>: <reason>` signed by who hands it over, and the history gains a `handed` line.
  Any agent that may write in the drawer hands it over, also when another agent holds it; it is the only thing that
  works on such a task. It is refused for a name that is no agent, a worker, an agent that cannot write in the
  drawer (tied elsewhere, or no permission in the personal drawer), the agent that holds it already, a closed task
  and a worker that hands it over, and it cannot go with another change. The receiver never gets two tasks in
  progress: it takes the new one with `kioku take`, which parks the other.
- `kioku move <task> --to <parent> --reason <why>` hangs the task under another parent and takes its children, its
  memories and its notes with it; its id, title, state, holder and drawer stay, and the parent it leaves lives on. The
  answer is `moved <id> | from <old parent or none> to <new parent>`, with ` | across drawers <a> to <b>` when the
  parent is of another drawer. The database applies the move (a hand-written `UPDATE` of the parent is refused) and
  writes `moved` in the task, `child_out` in the old parent and `child_in` in the new one, each with the reason.
  It is refused for a parent that hangs inside the task (`cycle`), the task itself, a parent it already hangs from,
  a closed task or parent, a task another agent holds, the same task alive under the new parent, a worker, and the
  personal drawer mixed with the others. Who may move is who may edit. A parent whose children an agent tied to
  some drawers does not see does not show or count them.
- `--after <task>` (repeated for several) says that the task goes after others: it waits for them while one of them
  is not closed. `kioku open` takes it and answers `... | after <ids>`; `kioku edit` puts orders with `--after` and
  takes them away with `--drop-after`, each with the reason of the edit, and answers `edited <id> | after` with a
  line `after added: <id>` or `after dropped: <id>` for each. One order that cannot be kept (itself, one that is
  there already, one that is not there to take away, a circle) rejects the whole edit. An order may link tasks of
  different drawers and may name a closed task or one another agent holds; it is never between the personal drawer
  and the others. `kioku show <task>` lists what it goes after (`after <id> | <state> | <title>`, ten at most) and,
  while it is open, `waits for: <ids>` (three ids, and how many more); `kioku show <parent>` ends the line of an open
  child with ` | waits for <ids>`. What an agent tied to some drawers does not see is neither named nor counted, and
  still makes the task wait. `kioku list --ready` brings the open tasks that nobody holds and that wait for nothing;
  it does not go with the state filters or `--by`, and `--limit` cuts it as it cuts any list.
- Every thing that happens to a task leaves an event.
- A task says when it is done with `--done-when <text>` (one sentence of at most 300 letters, given when it opens or in
  an edit with its reason, changed and never taken away). A task with a done-when is called a step. `show` tells it as
  `done when: <text>`. The database refuses to change it any other way.
- `kioku stuck <task> --missing <text>` marks a task with what it lacks (300 letters at most) and `--clear` takes
  the mark away. The mark is not a state: taking, parking and handing over leave it alone and it holds nothing back.
  Whoever may edit a task marks it; a closed task is reopened first. `show` tells it as `stuck: <text>`, a parent
  adds `| stuck: <text>` to the line of the child, and the history keeps each marking (`stuck`, `unstuck`).
- A task comes from a memory with `--decision <number>` (when it opens or in an edit with its reason; `--no-decision`
  takes it away). The memory must exist, be seen by the agent and count today: a replaced one is refused with the
  one that counts today and the option to use. `show` tells `decision: #<n> | <title> | current`, or `superseded by
  #<m>` with the command that pins the task to the one that counts. The database refuses any other way to change it.
- Replacing a memory lists the alive tasks that come from it (ten at most, and how many more), with the two ways to go
  on, and closes and changes nothing; the memory of another agent stays current and the answer says whose it is.
  `kioku show <memory>` ends with a `from this:` line for each task that comes from it. `kioku list --old-decision`
  finds the alive tasks that come from a memory that no longer counts.
- A task closed as done with a commit as its proof (with or without `--done-when`) needs that commit to exist in the
  repository of its drawer: the nearest one above the folder of the drawer, without leaving the house, wherever the
  command runs. A drawer with no repository, an ambiguous short hash, or git that fails or takes more than five seconds
  refuses the closing. Closing as abandoned and a proof that is not a commit need no repository.
- A closed step is not found by `kioku search`. `kioku show` of a live work lists its closed steps (ten, then `N
  more closed steps`); a closed work folds them into `N closed steps` and `--all` lists them.
- `kioku close --done` stops once, with exit 4 and nothing written, when a live step of the same work that is older than
  the task asks for an answer. A step asks when what the task keeps (its reason, a current memory of the task or a
  current memory of a step that names the task) names it by id (a whole word), or when it talks about the same as the
  task: they share 0.35 or more of the words of the shorter text, counted as the door of `save --task` counts, with the
  language of the house (`kioku admin language`). The text of the task is its title, why, description, the reason of the
  closing and the titles of its current memories; the text of the step is its title, short name, why and description.
  The done-when, the bodies of the memories, their notes and the history do not count, and a text with no word is like
  nothing. A step born after the task, a step of another work, the mother and the children of the task are only shown or
  left out. The work of a task is what hangs from its highest ancestor that is not an area: an area is never a step, and
  two works under the same area do not look at each other. An older task that waits for the owner and talks about the
  same never asks and never stops the closing: it comes out as `see <task> | <state> | <title> | for owner`, among the
  `see` lines of the stop or, when the closing is not stopped, after `closed <task> (done)`. One that what the task
  keeps names still asks, and neither is closed together with the task: `--also` with a task of the owner is exit 2 and
  says `owner` and the task; `--keep` answers it. The answer lists `ask` lines (`named in <where>`, `alike (<shared> of
  <shortest> words)`, or both in one line; `held by <agent>` when another agent holds the step), `see` lines (three
  lines at most, the `ask` lines first: the named ones, then the most alike ones, and with the same likeness the oldest)
  and `<n> more in the work`, and how to answer: `--also <step>` closes that step too, in the same write, with the same
  proof; `--keep <step>` and `--keep-all` leave steps alive. What did not fit stops again once the ones shown are
  answered. An answer for a task that is not a live task of the work is exit 2; a step that another agent holds is not
  closed together (exit 1). When there is an older live step to compare and the language of the house is a word the
  program does not know, the closing is refused (exit 1) and says to set it with `kioku admin language`.
- A memory or a jot belongs to a task when it is saved with `--task`. It takes the drawer of its task, wherever the
  command runs; naming another drawer is refused with the id of the task and its drawer. The answer says
  `task <id>` where a loose one says `loose`. The database refuses a task that does not exist or lives in another
  drawer, and any change of the task of a memory or a jot. Replacing a memory leaves the new one in the same task.
  Adopting copies the task. A task can be saved to after it is closed.
- The door of `save`, loose or with `--task`: the text of what is saved (the title, a line break and the body) is
  compared with the same text of each current memory of the drawer, the ones of the task and the rest, loose or in
  another task; superseded and archived memories, jots and other drawers do not count. It stops when one of the task
  is alike by 0.35 or more of the words of the shorter text, or one of the rest of the drawer by 0.7 or more; the floor
  itself stops. A loose memory has no task, so every memory of its drawer counts at 0.7. Nothing is written and the
  exit status is 4. The answer, on the standard output like every stop that asks, says `stopped before saving in
  <task>` (`stopped before saving loose in drawer <id>` for a loose one) and shows the three closest whole: a header
  (`does it correct #<number>?`, whose it is, `yours` or the name, its day and its title as data, and `in <task>` or
  `loose in the drawer` for the ones outside the task), the body quoted with `> ` up to 1500 letters (a longer one ends
  with `> ... cut at 1500 letters; read it whole with kioku show <number>`), and the command that corrects it:
  `correct it with: kioku supersede <number> --reason "<what changed>" -- "<title>" "<text>"`. Under the memory of
  another agent one more line says that `supersede` copies it and leaves it as it is, and to tell that agent (with
  `kioku note <task> <text>` when there is a task). It counts the others (`and <n> more`) and ends with `if it is
  another matter, repeat the command with --new <ticket>`.
- A memory that looks alike and that another agent corrected (see Replacing, adopting and linking) is not shown: each
  correction the caller sees comes in its place, with the line `  shown in place of #<number> of <owner>, which <agent>
  corrected` under its header and the command that corrects the correction. A memory is shown once, even when it also
  looks alike on its own.
- The ticket is ten letters worked out from the drawer, the task, the title, the body and the numbers of the memories
  shown; nothing is kept between calls. `--new <ticket>` saves only when the same command, run again, would stop with
  that ticket. `--new` with no value, a value that is not a ticket, the ticket of another text or another stop, and a
  ticket where the command would not stop are badly written (exit status 2), and the answer says that the ticket comes
  from the stop. The door runs after every other check, so a refusal never shows a title. `supersede`, `adopt` and
  `jot` do not go through it.
- `kioku show <task>` tells the live children (`child <id> | <state> | <title>`, with ` | debt` for a debt), then
  the current memories of the task, newest first. Up to ten come with the start of their body. From eleven an index
  comes in their place: a line each with the title cut to seventy letters and no body, the ones without an origin
  first and then the ones with `engram:` by the number of their origin, the highest first, twenty at most and how
  many more there are. A line says how many memories no longer count and how to see them; with `--all` they come
  apart, after the current ones, each saying `superseded by #<number>`, twenty at most. A task with nothing current
  says `none current`. The unverified jots of the task come last, under the heading `unverified jots, not memories`,
  the newest ten and how many more there are. `--all` with the number of a memory exits with 2.
- `kioku take <task>` shows, after the line that names the task, the note that parked it or the loose note left
  after it, then its agreements (what `kioku session agree` noted in any session that worked on it, twenty at most), its
  current decisions (eight at most) and its five newest other current memories, each with the start of its body, and how
  many more there are of each. Taking the task that is already held shows its agreements and its decisions. A take that
  is refused shows nothing of the inside.
