# Replacing, adopting and linking

How a memory is replaced, merged, adopted from another agent and linked to another one.

- `supersede` makes a new current memory in the drawer of the old one, with its type unless `--kind` says
  otherwise. The old memory is left whole and marked `superseded`, with who replaced it, when and why. The answer
  is the line `saved #<new> | drawer <id> | loose | kind <type> | supersedes #<old>` and then the `names:` line of
  what the new memory names, as `save` says it (see The map). `--reason` is required.
- A memory that is already superseded is not replaced again: the answer names the memory that counts today, the
  one at the end of the chain. A number that does not exist points at `kioku search`.
- `--merge` puts several memories under one new memory. The same memory twice is badly written (exit 2); one that
  is already superseded is refused with the memory that counts today. Either all of the list is replaced or
  nothing is. The memories of a list must be in one drawer.
- The memory of another agent is never touched. Replacing or merging it first makes a copy for the caller, with
  the origin `adopted:<agent>#<number>`, and replaces the copy, in one transaction. A copy made before is reused:
  the copy of today is the one replaced. `adopt` makes the copy alone, once; it refuses what is the caller's own,
  what was adopted already and what is superseded, and says which memory counts.
- The memory of another agent that someone corrected that way says so, and stays current and its owner's: nothing is
  stored for it, it is read from the copies. `kioku show` adds one line for each agent that corrected it, `corrected by
  <agent> in #<m> | <day> | <reason>`, where `#<m>` is the memory that counts today at the end of that agent's copy and
  the day and the reason are those of the replacement of the copy. A copy that was only adopted adds nothing. A
  correction whose memory of today lives in a drawer the caller does not see is not named.
- `link` has no direction and never repeats: joining two memories that are joined says so and adds nothing.
  Joining a memory to itself, to one that does not exist or to one that is superseded is refused.
- `save --origin engram:<1 to 18 digits>` keeps where a memory came from: its number in Engram, another memory
  store for assistants, when the memory was brought over from there. Any other origin is refused and points at
  `kioku adopt`. An owner does not hold the same origin twice while it is current; another owner may, and a
  replaced memory frees its origin. `kioku search engram:<number>` as the whole search finds the memories with
  that origin in any drawer, replaced ones included.
- The database keeps these rules even when it is written to without the program: a supersession or a link cannot
  be changed or deleted; what is superseded is not superseded again; a memory does not replace itself or form a
  cycle; a link joins two current memories, smaller number first, once; the state of a memory goes from `current`
  to `superseded` only when its supersession is born; the origin of a memory is checked when it is written and
  never changes. Each supersession and each link leaves an event.
