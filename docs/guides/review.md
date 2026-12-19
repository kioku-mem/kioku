# Alike memories and the review

How `kioku duplicates` and `kioku review` find what does not fit in the memory of a drawer.

`kioku duplicates` and `kioku review` only read: the connection they use cannot write while they run, and a test
compares the whole database before and after. Both measure how alike two texts are with the measure and the language
of the house (see Tasks): the language is read when the command runs, with stems and without the
empty words of the language, or whole words when the house has none, and a language that the program does not know
stops them with `kioku admin language`. The program holds no list of words of any language.

- Where they look: the drawer of the folder, the drawer of `--drawer`, or with `--all` every drawer but the personal
  one and the internal one, each memory and each case within its own drawer: what is the same in two drawers is not
  alike. The personal drawer is looked at only with `--drawer personal`, by the owner and the agents allowed in it. A folder of no
  drawer is told to give `--drawer` or `--all`; `--all` with `--drawer` is a wrong command line; an agent tied to
  other drawers sees only its own. A worker may use both; with no agent named they exit with 2. `--limit <n>` is a
  whole number from 1 to 1000, 20 by default.
- `kioku duplicates` compares the current memories: the text of a memory is its title, a line break and its body, and
  two memories are alike when the words they share are 0.7 or more of the words of the shorter one (7 of 10 counts).
  Two memories whose titles have words and the same words are alike with 100 whatever their bodies say. With
  `--tasks` it compares only the titles of the live tasks (`open`, `active` and `parked`), wherever they hang from,
  and two are alike when they share more than half of the words of the shorter title; closed tasks do not count.
  `--by words` is the only way of comparing; any other value of `--by` is refused with 2.
- The first line is `pairs of alike memories: <k> in drawer <id>, by words` (`tasks` with `--tasks`, `in every drawer`
  with `--all`, `none` instead of the number when there is no pair and nothing else follows). Then one line for each
  pair, the most alike first: `#<a> ~ #<b> | <percent> % | <title> | <title>`, the lower number first, or the ids of
  the tasks, the one opened first; with `--all` each line ends with ` | drawer <id>`. A title is shown as data, with
  the line breaks written out, and cut to 60 letters. `<percent>` is the words they share times 100 over the words of
  the shorter one, rounded down. After the lines that fit in `--limit`, `and <m> more: kioku duplicates ... --limit
  <n>` with the same options, and last the way to put them right: merge two memories with `kioku supersede <one>
  --merge <other>`, adopting first (`kioku adopt <n>`) a memory of another agent; or close one of two tasks with
  `kioku close <one> --abandoned --reason <why>`.
- A task that waits for the owner (`kioku open --for owner`) is compared like any other, and a pair that has one ends
  its line with ` | for owner: <id>` (both ids, the one opened first first, when both are of the owner), before the
  drawer. Then one more last line says how the owner's task is closed: `a task for the owner is closed only with the
  owner's word: kioku close <task for the owner> --abandoned --reason <why> --ok <phrase>`; it is there only when a
  line that is shown has the mark. An area is a place where work hangs, not a live task: it is not compared with the
  tasks or with the other areas, as `kioku list` and `kioku idle` leave it out; the tasks that hang from it are.
- `kioku review` says in one sentence that nothing smells wrong, or `review of drawer <id> (reads only, changes
  nothing):` and the sections that have something, in this order, each as `<name> (<k>):` with its cases indented by
  two spaces and at most `--limit` of them (then `  and <m> more: kioku review ... --limit <n>`):
  - `duplicates`: the alike memories together in groups (if A is alike to B and B to C, the three are one case), the
    biggest group first, as `#<n>, #<n>, ... | <title of the lowest> | <k> memories` with the first six numbers.
  - `typos` (only when the house has a language): a word of four letters or more is counted in how many current
    memories of the drawer it is. A word of five letters or more in one or two memories that is one key away from a
    word in three or more (two keys when it has more than six letters), that does not differ from it by more than two
    letters of length and that does not have its stem, is a typo. The fix is for the lowest memory it is in: replace
    it when it is yours, adopt it first when it is of another agent.
  - `ids and numbers that do not exist`: in the current memories and in the why, the description and the notes of the
    tasks that are not closed, an id of a task (`<drawer>-<4 lowercase letters or digits>`, standing alone) or a
    number of a memory (`#` and 1 to 18 digits) that no task or memory has, once for each text, with where it is cited
    and, for a task id, `maybe <id>?` when a task of the same drawer, one or two keys away, is among those looked at.
  - `pinned`: each memory with a paper (the paper of its newest pin) whose paper does not cite it. A replaced memory
    is not listed. The paper is read from the folder of the house exactly as it is written, never from outside it:
    an absolute path or a `..` that leaves the house is only reported; a symbolic link inside the house is inside.
- With no language the typos are not looked for and the last line of the answer says so. Replaced memories and closed
  tasks are not looked at.
