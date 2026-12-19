# The personal drawer

Who reads the personal drawer, who writes in it, and where it never comes out.

- Only the owner and the agents the owner allowed with `kioku admin agent add <name> --personal` or
  `kioku admin agent allow <name> --personal` read it and write in it (by showing, searching, listing, describing,
  saving, replacing, adopting, linking and jotting). Anybody else is refused with status 1; the message says it is the
  personal drawer, tells a regular agent `ask the owner to run 'kioku admin agent allow <name> --personal'` (never
  offered to a worker), and when saving says that `--drawer` picks another one. Nothing is shown and nothing is left
  saved.
- The owner can grant or revoke permission for an existing agent at any time with
  `kioku admin agent allow <name> --personal` and `kioku admin agent revoke <name> --personal`. Revoking does not delete
  or move anything the agent saved in the personal drawer: the owner still reads it. The owner cannot be revoked, and
  repeating either command when the agent is already in that state succeeds with status 0.
- A worker is never given that permission: adding or allowing one is refused, and the database refuses it too.
- The permission is a rule the programs keep, not a lock against a shell. Kioku takes the name of who calls from
  `KIOKU_AGENT`, which the launcher of each tool sets, and takes an `admin` command that comes without it as the person
  at the keyboard. An agent that runs any command it likes in a shell can call Kioku under another name or under none.
- It never comes out with what is common. A search that does not ask for it with `--drawer personal` shows nothing
  of it: not a memory, not a jot, and not the title or the number of what a common memory is linked to there.
- When a search by the owner or an allowed agent finds nothing and the personal drawer has something for the same
  words, the answer ends with one line, `note: <n> in the personal drawer: kioku search --drawer personal -- <words>`.
  It counts memories and unverified jots, shows nothing of them, and protects each word so the command can be typed as
  it is. When the search found something, the personal drawer has nothing, or the caller has no personal permission, it
  is not mentioned.
- An agent tied to some drawers with `--drawer` sees and writes only in those: the other drawers answer as if they
  held nothing, and `--all` searches only the drawers it is tied to. The personal drawer is its own only when it is
  on its list; without it the agent gets no hint about it either.
- Naming with `--drawer` a drawer that is not on its list (by id, by alias, `home`, `personal`, or a name that is not
  there) is answered, in every command that reads and in every command that writes, as a drawer that does not exist:
  status 1 and `unknown drawer '<name as typed>'`, with the ids of the drawers it sees. It is never told that the
  drawer exists, who it belongs to, or what alias is behind the id. From the folder of another drawer, with no
  `--drawer`, a write says that the agent is tied and to pass `--drawer <id>`, and names no drawer.
