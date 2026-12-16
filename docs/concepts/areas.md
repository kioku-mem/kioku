# Areas

What an area is: a topic of a drawer from which its tasks and memories hang.

An area is a topic of a drawer: a task at the first level with a short name, that nobody holds or takes, and from which
the tasks and the memories of the topic hang. It is opened with `kioku open --area "<title>" --name <name> --why <why>`;
the answer is `opened <id> | drawer <drawer> | open | area` and a second line that says how to put tasks into it,
`kioku move <task> --to <id>`. A task becomes an area by `kioku edit <task> --area --reason <why>`, with its short name.

- The database marks a task with `area`: 0 or 1. The mark is written when the task is born, or by an edit with its
  reason, and never goes back, not even by writing in the database by hand; there is no option to take it away.
- An area has a short name, and no other alive area of its drawer has it, whatever the capitals; a closed area leaves
  its name free, and reopening it is refused while another area has the name.
- An area is not an idea, a debt or a step with a done-when, and it goes in no order: it goes after no task and no task
  goes after it. It is not taken, not parked and not handed over; a note can be left on it.
- An area stays at the first level: it is not moved under a task or under another area. Tasks are moved into it.
- The edit that makes an area of a task that hangs from another one takes it to the first level with what hangs from
  it, and the history of the old parent says `child_out`. A task that another agent holds is not made an area; one that
  the caller holds, or that is parked, comes back open with nobody holding it.
- An area is not closed while a task hangs from it that is not closed, at any level, whatever is said with
  `--close-children` or `--children-to`; the refusal names the tasks and nothing is closed. A closed area is reopened
  open and held by nobody.
- `kioku list` leaves the areas out and, with no state, no `--by`, no `--all` and no other kind of list, ends with the
  line `areas (<n>): <name> <id> (<memories>), ...`. `kioku list --areas` lists them. `kioku show` starts the card of
  an area with `<id> | area | <title>`, and `kioku idle` does not ask about an area.
- The work of a task, which a close with a proof looks at, is its highest ancestor that is not an area.
- An area is never a task of the owner, and a task of the owner is never made an area: `kioku open --area ... --for
  owner` is a usage error that names `area`; `kioku edit <owner task> --area` is refused with `owner task`, with the
  phrase of the owner or without it, for an agent and for the owner; `kioku edit <area> --for owner` and `--for <agent>`
  are refused with `an area is not taken`, and so is `kioku take <area>`. An area with a live task of the owner under
  it, at any level, is not closed by anybody and closes nothing: the refusal names the task, says `area` and shows how
  the owner task is closed (`--ok <phrase>`). The database refuses the same when it is written by hand.
- Every refusal of an area says what to do instead: take, give, move, order, close, make by hand.
- Nobody holds an area, so the rung of a session is never one: an edit that makes an area of the task that is the rung
  of the session takes the rung away and says `rung none | <id> is an area now`.
