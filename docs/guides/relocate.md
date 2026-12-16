# Relocating a tree of tasks

How a task, the tasks below it and their memories move to another drawer, and how that is undone.

- `kioku admin relocate <task> --to <drawer>` moves the tree of a task to another drawer: the task and every task below
  it that lives in the same drawer, open or closed, with the memories (of any state) and the jots of those tasks. No
  id changes: a task keeps the id it was born with, so the id of a task may start with another drawer than the one it
  lives in. A task that hangs from the tree but lives in another drawer (because it was moved there alone, or hung
  there with `kioku move`) stays, with everything that hangs from it. Memories and jots that belong to no task of the
  tree, and the other tasks of the drawer, stay too. Only the owner relocates; to anyone else the message says `owner`.
- Without `--yes` it is a dry run and writes nothing: `would relocate <task> | from <a> to <b> | tasks <t> | memories
  <m> | jots <j>`, a line `stays <task> | drawer <c>` for each task of another drawer that hangs straight from the tree
  (what hangs from that one is not named), and the way to do it. With `--yes` it answers `relocated <task> | from <a>
  to <b> | tasks <t> | memories <m> | jots <j> | relocation #<n>`, where `<b>` is the id of the drawer even when it was
  asked for with an alias. The history of the task says `relocated | from <a> to <b> | relocation #<n>`.
- It is refused (status 1, nothing written, in the dry run too) for a task or a drawer that is the personal one, for the
  drawer the task already lives in, for a drawer or a task that does not exist, for an idea or the parent of the ideas
  (alone or inside the tree), for a live task of the tree that has a live twin in the new drawer (the same title, the
  same mark and the same place: what `kioku open` refuses; the message names the other task), and for a task of the
  tree that an agent holds, active or parked (`held by <agent>`). A missing `--to` is badly written (status 2).
- Areas and the tasks of the owner. An area is never relocated, alone or with the tasks that hang from it: the message
  says `area` and gives the way (leave it, or take its tasks out of the area with `kioku move` and relocate them one by
  one). A task that hangs from an area of its own drawer is refused with the order that takes it out, written with the
  ids (`kioku move <task> --to <other task> --reason <why>`, with `--ok <phrase>` for a task of the owner); when the
  drawer has no other task of work to move it to, the task goes, still hanging from the area, which stays in its
  drawer: the dry run and the answer have a line `hangs from area <area> | drawer <a> | the area stays there`, and the
  history says `... | hangs from area <area>`. A task that waits for the owner and that the owner holds parked is not
  `held by`: the owner is who relocates, so it goes with its tree, without a phrase, and stays the owner's (mark,
  state and holder as they were). An undo leaves every mark as it was.
- It is one transaction: if anything fails halfway the message says that nothing was relocated and nothing is. The
  checks of the database stay on: a relocation never leaves a row that breaks a rule.
- What is saved in the tree afterwards falls in the new drawer. A search from the new drawer finds the memories that
  moved and one from the old drawer does not; a memory that moved is still found by its number. In a search, a "see
  also" that leads to a memory of another drawer says which: `see also #<n> (drawer <id>): <title>`.
- `kioku admin relocate` alone lists the relocations, one line each: `relocation #<n> | <task> | from <a> to <b> | tasks
  <t>`, or `no relocations`.
- `kioku admin relocate --undo <n>` is a dry run that says `would undo relocation #<n> | from <b> back to <a> | tasks
  <t> | memories <m> | jots <j>`; with `--yes` it brings back every task, memory and jot that the relocation moved and
  the memories and jots saved after it in those tasks, and answers `undid relocation #<n> | ... | relocation #<k>`.
  What already lived in the other drawer and the tasks born in it afterwards stay. The return is another relocation
  (`relocation #<k>`, in the list as `... | undo of #<n>`, and in the history as `relocated | from <b> to <a> | undo of
  #<n>`). It is refused for a relocation that is already undone (`already`), for one that does not exist (the message
  names the number), for the return of another (`undo`), for one whose things a later relocation moved again (the
  message names `relocation #<k>`: undo that one first), for a task that an agent holds and for a task that has a live
  twin in the drawer it would go back to. `--undo` goes alone: with a task or `--to` it is badly written.
- The database keeps these rules too, for a writer that skips the program: the drawer of a task, a memory or a jot
  changes only with the row of a relocation that says so (the newest row, from where it is to where it goes); the
  tables `relocation` and `relocation_row` are never changed or deleted; only the owner writes a relocation; and the
  rows refuse the personal drawer, an idea, an area (`an area is not relocated`), the drawer a thing already lives in
  and a task that an agent holds (not the task of the owner that the owner holds parked).
- The migration that makes this possible rebuilds the tables `task` and `event`, so it runs with foreign keys off and
  `legacy_alter_table` on (see `migrate.rs`: a migration that rebuilds a table is marked, and no foreign key may be
  broken when it ends). The rule about the form of the id of a task is the trigger `task_id_has_a_form`, which looks
  at the birth of the task only.
