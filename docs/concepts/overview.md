# What Kioku is

What a house, a drawer, an agent and the owner are, and what Kioku does with memories and tasks.

Kioku is a memory store for AI assistants, written in Rust on top of SQLite. A *house* is a folder that holds a
`.kioku` folder with one database file. Memories are saved into *drawers* by *agents*; one *owner* keeps the list of
agents and drawers.

An agent saves memories, finds them by words and opens each session with the brief of its drawer: its health, what is
alive in it and what waits for the owner. The memories make a map of the things they talk about and the cables between
them. Work lives in tasks, which an agent opens, takes, parks, hands over and closes with its proof, and a session keeps
its agreements and what is left to review. Hooks start Kioku by itself at moments of a session of Claude Code,
Antigravity and OpenCode, `kioku-mcp` gives its commands to assistants as tools of the Model Context Protocol, and
`kioku admin install` writes both into the settings of those tools.

A memory is never edited or deleted: a new one replaces it and the old one stays, with who, when and why. A task is
never deleted either: it changes only through its steps, its edits and its handovers, each with its reason, and the
history keeps what it said before.
