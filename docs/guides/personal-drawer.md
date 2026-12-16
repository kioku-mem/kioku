# The personal drawer

Who reads the personal drawer, who writes in it, and where it never comes out.

- Everybody reads it: every agent and every worker, with `show`, `history` and `search --drawer personal`.
- The owner and the agents the owner allowed with `kioku admin agent add <name> --personal` write in it, by saving,
  replacing, adopting, linking and jotting. Anybody else is refused with status 1; the message says it is the
  personal drawer and, when saving, that `--drawer` picks another one. Nothing is left saved.
- A worker is never given that permission: adding one is refused, and the database refuses it too.
- It never comes out with what is common. A search that does not ask for it with `--drawer personal` shows nothing
  of it: not a memory, not a jot, and not the title or the number of what a common memory is linked to there.
- When a search finds nothing and the personal drawer has something for the same words, the answer ends with one
  line, `note: <n> in the personal drawer: kioku search --drawer personal -- <words>`. It counts memories and
  unverified jots, shows nothing of them, and protects each word so the command can be typed as it is. When the
  search found something, or the personal drawer has nothing, it is not mentioned.
- An agent tied to some drawers with `--drawer` sees and writes only in those: the other drawers answer as if they
  held nothing, and `--all` searches only the drawers it is tied to. The personal drawer is its own only when it is
  on its list; without it the agent gets no hint about it either.
- Naming with `--drawer` a drawer that is not on its list (by id, by alias, `home`, `personal`, or a name that is not
  there) is answered, in every command that reads and in every command that writes, as a drawer that does not exist:
  status 1 and `unknown drawer '<name as typed>'`, with the ids of the drawers it sees. It is never told that the
  drawer exists, who it belongs to, or what alias is behind the id. From the folder of another drawer, with no
  `--drawer`, a write says that the agent is tied and to pass `--drawer <id>`, and names no drawer.
