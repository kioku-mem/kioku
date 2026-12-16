# Pinning a memory to its paper

How a memory says in which paper its rule lives.

- `kioku pin <number> <paper>` says in which paper the rule that a memory holds lives. The paper is one argument of
  one line and at most 200 letters, counted as letters; it does not have to be a path that exists. The answer is
  `pinned #<number> | lives in <paper>`, with ` | was <old paper>` when the memory lived in another paper.
- Only the owner of a current memory pins it. The memory of another agent is refused with whose it is and
  `kioku adopt <number>`; a memory that was replaced is refused with `kioku pin <number that counts today>`; an
  archived memory, the same paper again, a worker and a call with no agent are refused too. A memory that does not
  exist, or that an agent tied to other drawers does not see, is `no memory`. A refusal writes nothing.
- `kioku show <number>` has the line `lives in: <paper>` before the title. A line of a memory in a search, in a task
  that holds it or when a task is taken ends with ` | lives in <paper>`. `kioku history <number>` has a line
  `#<number> pinned | <agent> | <date> | <paper>` for each time a memory of its chain was pinned, the oldest first.
- When a memory is replaced or merged the new memory lives in the paper of the memory that is replaced; when that
  one was not pinned, in the paper of the first merged memory that was, in the order the numbers were given. The old
  memory keeps its pin as history. A memory that nobody pinned stays unpinned. The replacement of the memory of
  another agent replaces a copy that nobody pinned, so the new memory is not pinned.
- The database keeps these rules even when it is written to without the program: a pin is a row of `pin` (memory,
  paper, agent) that only the owner of a current memory makes, with a paper of one line and at most 200 letters, not
  twice in a row for the same paper; a pin cannot be changed or deleted; it leaves its event; and a replacement
  that is written by hand passes the pin in the same transaction.
