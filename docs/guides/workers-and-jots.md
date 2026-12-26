# Workers and jots

What a worker may do, and how a jot leaves a note that is not a memory.

- A worker reads what an agent reads and writes nothing but jots. `save`, `supersede`, `adopt`, `link` and `wire` are
  refused with status 1; the message names `kioku jot` and says to put the note in the report. The database refuses
  a memory, a replacement or a link in the name of a worker even when it is written to without the program.
- `kioku jot` is open to every agent. The answer is one line,
  `jotted #<number> | drawer <id> | loose | unverified`, with ` | job <name>` at the end when there is a job. The
  program sets who (the caller), when and the state; jots have their own numbers. The drawer is the one of the
  folder or the one given with `--drawer`, never a guess: outside a drawer the command exits with 1 and names
  `--drawer`, and an unknown drawer is said to be unknown. An empty text exits with 2. The same text twice is two
  jots.
- The job is a label that whoever launches the worker gives in `KIOKU_JOB`: 1 to 64 lowercase letters, digits, `-`
  and `_`. Any other value does not stop the jot: it is kept without a job and the answer names `KIOKU_JOB`. The
  program reads no other file to find the job.
- A jot is born `unverified`. The database never lets one be deleted or changed, except that an agent that is not a
  worker may review it once, from `unverified` to `accepted` or `discarded`, and says who in the same statement.
  Each jot and each review leaves an event. Closing a task discards its unverified jots, so read them before closing.
