# Tasks that wait for the owner, and disputes

How a task waits for the answer of the owner, and how two memories that disagree go to the owner.

An owner task is a task that waits for the answer of the owner of the house. The owner is the agent of the kind
`owner`; `--for owner` always means him, whatever his name, and no other value of `--for` is understood when a task is
opened. The mark is `task.for_owner`, 0 or 1.

- `kioku open --for owner --why <why> [--parent <task>] [...] [--] <title>` opens one. It is born `parked`, held by the
  owner of the house and marked, with the note `waiting for the owner` written by whoever opened it. The answer is
  `opened <id> | drawer <drawer> | parked | for owner`. `--after` and `--idea` with `--for owner` are refused
  (exit 2, the order is put later with `kioku edit <task> --after <task> --ok <phrase>`); a worker leaves a jot; with no
  agent the exit is 2. The usual door against alike tasks applies. `kioku show` has a line `for owner: <name>` and
  `kioku list` ends the line of the task with ` | for owner`.
- **The phrase** is what the owner said, in words. An agent that is not the owner passes `--ok "<phrase>"` to each
  command below that changes the task. The phrase is kept as a memory of the kind `decision` of that task, written by
  who passes it, and the answer says `proof: memory #<number>`. It cannot be empty, has at most 10000 bytes and no NUL
  character. **A phrase serves one command**: the database closes it when the command ends, so it opens no second
  change. The owner changes his own tasks with no phrase and none is kept. `--ok` on a task that is not an owner task is
  exit 2 and says so.
- **Closing**: `kioku close <task> --done --reason <why> --ok <phrase>` closes it with the phrase as its proof (any
  other proof is refused); `--abandoned` needs the phrase too, except for the owner. The task stays held by the owner and
  marked. The agent that closed it reopens it with `kioku reopen`; it comes back `parked`, held by the owner and marked.
  The owner reopens what he closed.
- **Changing**: the title, the reason, the description, the done-when and the memory it comes from (`kioku edit`), its
  mother (`kioku move`), its order (`--after`, `--drop-after`) and its stuck mark (`kioku stuck`) need the phrase. The short
  name does not. Nobody but the owner takes the task.
- **Giving and taking**: `kioku edit <task> --for owner --reason <why> --ok <phrase>` gives the task to the owner, and
  only a task that nobody holds goes (for a held one the answer says to open a child task with `--parent` and `--for
  owner`). `kioku edit <task> --for <agent> --reason <why> --ok <phrase>` takes it from the owner. The owner passes
  his own with no phrase. The owner is not given a task by his name: `--for <his name>` is exit 1 and points to `--for
  owner`. Without `--ok` the answer is exit 2 and names the flag.
- **Passing children on**: `kioku close <mother> --abandoned --children-to <task>` moves every live child, and that is
  a move of an owner child, which needs the phrase. An agent is refused when a live child waits for the owner: nothing
  is closed or moved, and the answer names the child and the way (`kioku move <child> --to <task> --reason <why> --ok
  <phrase>` first, or the owner closes the mother). The owner passes them on himself. `--close-children` does not
  reach an owner child either: the owner holds it, so the order is refused as for any child that another agent holds.
- **The database refuses it too**, for anybody that writes to it without the program: the owner mark changes only with
  a handing over; a task of the owner is born parked, held by the owner and marked; only the first parking note of such
  a task is loose; closing it as done needs a decision of the task written by the agent that closes it; changing,
  handing over, moving, putting in order and marking stuck need an open phrase (a decision of the task by that agent,
  the newest memory of the house, linked in `owner_phrase`); a task is not passed on with `children_to` by an agent
  while it has a live child that waits for the owner. A phrase that was written by hand can serve more than one row until
  another memory is saved: the database has no way to tell commands apart.
- `kioku dispute <n> --against <m> [--why <text>]` takes the numbers of two memories, with or without `#`. It opens
  one task for the owner, titled `resolve #<n> against #<m>`, in the drawer of the first memory, created by who
  disputes, parked, held by the owner and marked, with the note `waiting for the owner`; `--why` is its reason, and
  with none it says that the two memories say different things and the owner decides. The answer is `disputed #<n>
  against #<m> | task <id> | for owner`. The memories stay current. The same pair, in any order, by anybody and also
  at the same time, opens no second task: the answer is exit 0 with `already with the owner: <id>` and the way to leave
  a note. Once the owner closed it, the pair is refused with his answer. Refused with exit 1: the two memories are the
  caller's (the answer points to `kioku supersede`), one is not current, one does not exist or the caller does not see
  it, a worker (the answer points to `kioku jot`). Exit 2: a number that is not a number, a missing `--against`, the
  same memory twice, no agent. Nothing is written in any refusal. The database keeps a dispute of two different current
  memories, one for each task and one for each pair, and does not let it change or go.
- `kioku show <memory>` and `kioku show <task>` say `in dispute: <task> | <title> | the owner decides` while the owner has not
  answered, and `resolved in <task>: <why it was closed>` after.
