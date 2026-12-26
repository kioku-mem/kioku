# Searching

How `kioku search` finds memories by words and what its answer holds.

- The words are joined with OR, so one more word never empties the answer. A group is two or more words that only
  signs lie between, with no blank: `3-dec`, `2031-02-07`, `house-0abc`, `docs/notes.md`. A group is looked for as
  a phrase, its words one after the other and in that order, whatever the signs between them are in the text: `3-dec`
  finds a text that says `3-dec`, `3 dec` or `3/dec`, and does not find `dec 3`, a lone `3` or a lone `dec`. A blank
  ends a group, also inside one argument between quotes (`"3-dec 2031-02-07"` is two groups), and two arguments are
  always two groups. A word alone is a group of one. Groups and loose words are joined with OR, so `kioku search
  3-dec printer` finds what says the phrase and what says the word. A group typed twice with the same words is looked
  for once. Capitals do not matter, and neither do accents with the default splitter. What is typed is only text:
  quotes, brackets, `*`, `:`, `AND`, `OR` and `NEAR` are searched as letters or left out, or are signs inside a group.
  A search with no word in it exits with 2. The limit of 32 words and of 100 letters counts words, in all the groups
  together; a group that does not fit is cut to the words that do, and the answer says so.
- A word of more than 7 letters is looked for by its first 7 letters, and a word of 7 letters or fewer is looked
  for whole: `relocating` finds `relocated` and `relocation`, and `printer` does not find `printers` while
  `printers` finds `printer`. Inside a group the same rule holds for every word, wherever it stands in the group, at
  the start, in the middle or at the end: `relocating-printers` finds `relocation printers`, `stock-relocating` finds
  `stock relocated`, and `red-printer` does not find `red printers` (the index lets each word of a phrase be asked by
  its start, so no word of a group is looked for whole against this rule). Digits and the letters of
  any alphabet count one each; a combining accent written as a separate mark is not a letter and stays with the letter
  it follows. The cut is the same for the memories, the common areas, the tasks, the jots and the count of the personal
  drawer, and with both splitters. Two words that start the same weigh as one word. The first line of the answer
  shows each group as it was typed, in lower case and with its signs (`search for "3-dec"`), not its words one by one
  and not their first letters; a character that could act on a terminal inside the signs of a group is shown as a
  hyphen.
- Without options a search looks in the whole house, every drawer but `personal` and `system`, and the first line says
  so and names the drawer of the folder where it runs, the one that weighs more (see the order below): `search for
  "<group>" in the whole house, drawer <id> weighted`. Outside every drawer nothing weighs more and the first line ends
  `in every drawer except personal and system`. `--all` is accepted and means the same as no option. `--drawer <id>`
  looks only in that drawer. `personal` comes out only with `--drawer personal` for the owner and the agents allowed in
  it; `system` never. An agent tied to some
  drawers searches only those, and from the folder of a drawer it is not tied to it searches all of them.
- When a word or a run of words of the search is the name or an alias of a thing of the map that the caller sees
  (whole words, compared in the plain form of the map), the answer starts with a block for each such thing, three at
  most. Its first line is the one of `kioku thing`: `thing <name> | <kind or no kind> | drawer <id>`, with ` | fixed`
  at the end when the owner fixed it. Then one line for each kind and way of its live cables, with the names of the
  things on the other side, each once, in the order of `kioku thing`: `  <kind> <thing>: <name>, <name>` when the
  cable goes to the thing and `  <thing> <kind>: <name>` when it leaves from it, forty names at most and then `and <N>
  more`; `  cables: none` when it has none. The last line gives the order that shows all of it: `  all of it: kioku
  thing '<name>:<kind>' --drawer <id> --all-cables`. The longer run of words goes first, then the one typed first;
  among the things of one run, the drawer of the folder, then `home`, then the others. The things are looked for in
  every drawer the caller sees, or with `--drawer` and `--task` in that drawer and in `home`. A word that names no
  thing brings no block. When the words name a thing and no memory matches them, one line under the blocks says so:
  `no memory matches the words`.
- Then each memory has a line that starts with its number and says its type, whose it is (`yours` or the name of the
  agent), its date and its title, with its whole body quoted underneath, every line with `> `, while the bodies
  written stay within 6000 letters. The first current memory always comes whole up to 3000 letters: a longer one is
  cut after its last whole word before that, and `  cut here; read all of it with: kioku show <number>` follows it. A
  memory whose body does not fit in what is left comes as its first line only, after the others, under `titles only,
  no room for their text here; read one with: kioku show <number>`. A memory written whole never says `cut here`.
- A current memory of another agent that someone corrected (see Replacing, adopting and linking) comes as its first
  line and one line for each correction, `  corrected by <agent> in #<m>`, with no body: it takes none of the 6000
  letters and is never the first memory written whole. When its correction is found too, it comes right after it. A
  correction the caller does not see is not named, and the memory then comes as any other.
- Under each memory written whole, `  names: <thing> (<kind>), <thing> (<kind>)` says the things of the map it
  names, by a mention or by its text, that the caller sees (see The map), each once, in the order of their plain
  names, eight at most and then `and <N> more`; a thing with no kind says `no kind`. A memory that names none has no
  such line. A retired mention and a merged thing do not count.
- Five memories come by default. When there are more, a line after them says how many and gives the command with
  `--limit` that shows them; a group goes between quotes in it (`-- '3-dec'`), so that typed as it stands it looks for
  the same. A search that started in the drawer of the folder gives it with `--all`.
- After them, `connected by the map:` brings at most five current memories that do not match the words but name a
  thing of the blocks above, by a mention or by their text (see The map), in the place searched, the newest first,
  each once. Each is its first line followed by `| names <thing>`: `| names Kiln`. A memory that only mentions a thing
  one cable away is not brought: its cable is already in the block of the thing. A memory, a thing or a mention that
  the caller does not see is neither shown nor counted, the personal drawer included. No block comes when nothing is
  connected.
- The block of the common areas (see Common areas) comes after them; a memory already printed above as a hit is not in it.
- The unverified jots that match come after the memories, in a block headed `unverified jots, not memories`. Each is a
  line `jot #<number> | <author> | <day> | drawer <id>`, with ` | job <name>` when it has one, and under it its whole
  text, every line quoted with `> ` and control characters escaped. The jot of whoever searches says `yours`. Accepted
  and discarded jots never show. They are bounded like the memories (the whole house without the personal drawer,
  `--drawer` or `--task`), count five by default apart from the memories, and say how many more there are. A search that
  finds only jots does not say `nothing found`.
- The current memories come first; the superseded ones follow when the current ones leave room, so an old word still leads
  to what counts today. Among the memories of one state the best match goes first, with the title weighing three times the body and, when the
  search starts in the drawer of a folder, the match of a memory of that drawer counting a quarter better (its score
  times 1.25), so it goes first only when it matches about as well; then the newest. A superseded memory comes
  without its body and with the command to read the memory that counts today.
- Each state of the memories has its own index, so how often a word appears in superseded or archived memories never
  changes the order of the current ones.
- An archived memory does not come in a search and is not counted in it. `--archived` looks for the archived ones too:
  they come after the current ones and before the superseded ones, marked `archived` and without their body, and up to half
  of the answer is kept for them. What an archived memory had replaced goes with it: it comes only with `--archived`. A search by origin (`engram:<number>`) finds a memory in any state without the option.
- Under each memory come the memories one hop away, at most five: the one that replaced it and the ones it is
  linked to. A line counts the rest and says how to see them. A hop the agent cannot see is neither shown nor
  counted.
- `--task <task>` looks only in the memories and the unverified jots of that task, from any folder, and finds no
  tasks. A search by origin (`engram:<number>`) with `--task` brings only the memory of that task with that origin.
  A task that does not exist exits with 1 and names its id. `--drawer` and `--all` with `--task` exit with 2: the
  task already narrows the search. A search inside a task never hints at the personal drawer.
- Tasks match too, by their title, their reason and their notes, alive or closed. They come after the memories and
  the jots, in a block headed `tasks:`, one line each in the form of `kioku list` (a closed one says how it ended,
  and in a search of the house each says its drawer). They are bounded like the memories, count five by default apart from the
  memories and say how many more there are. A search that finds only tasks does not say `nothing found`. A task just
  opened and a note just written are found at once, with either splitter.
- The index follows the memories: saving a memory indexes it in the same transaction. A house made before the
  index existed gets it, built from its memories, the first time the program opens it.
- The splitter is a setting of the house. `unicode61` is the default: words, with capitals and accents ignored.
  `trigram` cuts text into pieces of three letters, ignores accents too and also finds a language that has no
  spaces; a piece shorter than three letters finds nothing. With `trigram` a group is not a phrase: its words are
  looked for one by one and joined with OR, as they were before groups existed. Only the owner changes it, and the
  indexes of the three states are rebuilt in one transaction.
