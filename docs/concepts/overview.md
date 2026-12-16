# What Kioku is

What a house, a drawer, an agent and the owner are, and what Kioku does with memories and tasks.

Kioku is a memory store for AI assistants, written in Rust on top of SQLite. A *house* is a folder that holds a
`.kioku` folder with one database file. Memories are saved into *drawers* by *agents*; one *owner* keeps the list of
agents and drawers.

This stage has the database and the first commands: open a house, register agents and drawers, save a loose
memory, show it, search the memories by words, replace, merge, adopt and link memories, leave jots, ask whether
the memory works, and run the cycle of a task: open it, take it, park it, leave notes, close it with its proof, reopen
it and list them, edit its text, hand it over to another agent, hang it under another task and put tasks in order, and give drawers a long name, more folders and a
description and list them with their work. A memory is never edited or deleted: a new one
replaces it and the old one stays, with who, when and why. A task is never deleted either: it changes only through
its steps, its edits and its handovers, each with its reason, and the history keeps what it said before.
