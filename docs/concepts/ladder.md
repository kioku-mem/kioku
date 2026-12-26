# The ladder

How `kioku ladder` answers where a session goes: the work, its steps and the rung.

`kioku ladder [<task>]` answers "where am I?" after a pause: the task is the one given or, with none, the rung of the
session (see Sessions). It reads and writes nothing: not the database, not the notes of the session, not the time of
the file. Any agent and any worker may ask, and the answer is the same for the same task and session.

- The answer, line by line: `ladder <rung> | work <work> | session` (`given` when the task was named), the line of the
  work with its title and state (and who holds it when it is active or parked), `  why:` and, when it has one,
  `  description:`, then `rungs of <mother> | <title>:` with one line for each child of the mother of the rung (all the
  states, the oldest opened first, the rung among them and marked ` <- here`), then the decisions of the line, the
  count of the other current memories of the line and one last line that says how to change the ladder.
- The work is the highest task above the rung that the caller sees and that is not an area. When the rung is the work,
  its own children are the steps. A work with no children and no mother has no steps.
- An area is named, never climbed: when the work hangs from an area that the caller sees, one line
  `area: <short name> (<id>) | kioku show <id>` comes once, after the work, its why and its description and before the
  steps, and a work that hangs from no area has no such line. The area is not a mother of steps and nothing known about
  the area or about another work of the area is a decision of the line. A work moved into an area (`kioku move <task>
  --to <area>`) is still a work. An area has no ladder: `kioku ladder <area>` is refused (status 1), says that it is
  an area and not a step and gives the way, `kioku show <area>`; nothing is written.
- The agreements of the rung and then of the live tasks above it (see Sessions) come under `agreements:`, before the steps,
  so an answer that a hook has to cut keeps them: the nearest task first and the newest of each first, ten at most, each
  as `#<number> | <task> | <key>: <text>`; `<n> more agreements` counts the rest. They are not counted again among the other
  memories. With none there is no such heading, and a closed task shows none.
- The line of the rung is the rung, every task above it up to the work and every task that hangs from it. A decision
  is a current memory of the kind `decision` of a task of the line (a rejection is saved as one); the field `decision`
  that `kioku show` prints for a task is another thing and counts here only when that memory is already a decision of
  the line. Ten at most are shown, the newest first, each as `#<number> | <task> | <title>` and the first line of the
  body that is not blank, cut to 160 letters; `<n> more decisions` counts the rest. The age of a decision is the oldest
  creation date among the memory, the ones it replaced (through the whole chain) and the ones merged into it.
- Sixty steps at most are listed; `<n> more rungs` counts the rest and the rung is shown on its own line after it when
  it does not fit. A full answer has at most 104 lines.
- Everything a person wrote comes out quoted: a line break and every control character are escaped, and the text of the
  mark is written with its space escaped (`<-\u{20}here`), so the mark of the rung comes once.
- Without a rung (no session, a session no command has touched, or a name that is not a session) the answer is
  `ladder | no rung` and two lines with the ways forward: it never falls to what is in progress. A closed session shows
  the rung it archived and stays closed: the file is read where it is, with no lock, and neither moved nor touched. A
  file of notes that is damaged or empty is told with status 1, the word `damaged` and its path, and left where it is.
- An agent tied to some drawers sees only the tasks of those drawers: a task of another is refused (status 1) without
  its title, the climb to the work stops below a mother it does not see, and children, decisions and counts of other
  drawers are neither shown nor counted. Hanging a task from another mother (`kioku move`) changes the ladder with
  nothing to store: the mother is read when asked.
- The query is one read transaction, so a ladder never mixes two moments, and the climb and the descent have no depth at
  which they fail.
