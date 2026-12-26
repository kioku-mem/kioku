# The server for assistants

What `kioku-mcp` offers: its tools, what comes back, who calls and its limits.

`kioku-mcp` is a second program. It speaks the Model Context Protocol on its standard input and output, one JSON
message per line, so that an assistant can use the memory without a terminal. It has fourteen tools named for what they
are for, each of which turns its fields into the words of one command of the `kioku` program, and a generic one for
the other commands; each gives back what that program would have printed. It calls the same function that `kioku`
calls, so both have the same reader of commands, the same rules and the same refusals. Before it calls that function
the server does three things and no more: it runs nothing when nobody said who calls, it reads the fields of the tool
closed, and the generic tool refuses `hook` and [the commands of the person](#the-commands-of-the-person).

The server is the same for every client: nothing in it looks at which client it talks to, and the answer of a tool is
the answer of its command with nothing put before it. The names, the descriptions and the answers carry the way to use
the memory, because some clients show the model only the names of the tools.

The server opens no network socket and no port and writes nothing outside the house: not in the temporary folders, not
in the folder of the user and not in the folder it runs from. It writes nothing on its error output. It keeps nothing
between two calls but the name of its own session (below): every call opens the house, runs and closes, as a command
of the terminal does, so a house that appears, changes or goes away between two calls is seen as it is by the next one.
Two calls at the same time queue in the database like two terminals. It is built by `cargo xtask dist` next to `kioku`.

## The tools

The list is the same for every client, in this order and in one page. Each name begins with `memory_` and ends with the
word of its command; the five of tasks add `_task`. The names and the command each tool runs live once, in the table
`tool_names` of the terminal library, which the hooks read too.

| Tool | Fields (needed first) | Runs |
|---|---|---|
| `memory_brief` | `drawer` | `kioku brief [--drawer <id>]` |
| `memory_search` | `words`; `drawer`, `task`, `limit`, `archived` | `kioku search [--drawer <id>] [--task <task>] [--limit <n>] [--archived] -- <words>`, the words split on spaces |
| `memory_show` | `what`; `all` | `kioku show [--all] <what>` |
| `memory_thing` | `name`; `kind`, `drawer`, `all_cables` | `kioku thing <name>[:<kind>] --drawer <id>` or `--all` when no drawer is given, `[--all-cables]` |
| `memory_save` | `kind`, `title`, `body`; `task`, `drawer`, `things`, `new` | `kioku save --kind <kind> [--task <task>] [--drawer <id>] [--thing <thing>]... [--new <ticket>] -- <title> -`, the body as input |
| `memory_supersede` | `number`, `reason`, `title`, `body`; `merge` | `kioku supersede <number> --reason <why> [--merge <number>]... -- <title> -`, the body as input |
| `memory_jot` | `text`; `task` | `kioku jot [--task <task>] -- <text>` |
| `memory_open_task` | `title`, `why`; `parent`, `name`, `description`, `done_when`, `after`, `drawer`, `for_owner`, `idea`, `new` | `kioku open` with those options and the title; with `idea` true, `kioku open --idea <title>` |
| `memory_take_task` | `task`; `relay` | `kioku take [--relay] <task>` |
| `memory_note_task` | `task`, `text` | `kioku note <task> <text>` |
| `memory_park_task` | `task`, `note` | `kioku park <task> --note <note>` |
| `memory_close_task` | `task`, `outcome` (`done` or `abandoned`), `reason`; `proof`, `close_children` | `kioku close <task> --done` or `--abandoned`, `--reason <why> [--proof <proof>] [--close-children]` |
| `memory_session` | `do` (`show`, `agree`, `pending` or `drop`); `key`, `text`, `from`, `session` | `kioku session <do> [<key>] [<text>] [--from <who>]` |
| `memory_close_session` | `session` | `kioku session close` |
| `memory_command` | `words`; `input` | the words of any command but `hook` and those of the person, as a list (`["list", "--all"]`) or as one line (`kioku list --all`) |

Every field is a text but these: `limit` and `number` are whole numbers, `merge` a list of whole numbers, `things` a
list of texts, `words` a list of texts or one line (see The generic tool), and `all`, `all_cables`, `archived`, `relay`, `for_owner`, `idea`,
`new` (of `memory_open_task`) and `close_children` true or false. A whole number may also come as its digits in a text
and true or false as the text `true` or `false`, because some clients send them so; a null is a field left out. `kind`,
`outcome` and `do` take only the words of their list. Each value is one word of the command, but a line in `words`,
which the server splits into words itself: no shell and no interpreter reads it, and a line break, a quote or a text
that looks like a command or an option is data. No tool has a field for another caller, another house or another folder.

Each tool has a title, a description and the four hints: `memory_search`, `memory_show` and `memory_thing` only read and
say so, the others do not, none deletes anything and none reaches outside. The tools of every day carry `"_meta":
{"anthropic/alwaysLoad": true}`, so that a client that knows the key loads them without being asked: every tool but
`memory_jot`, `memory_park_task` and `memory_close_session`, which a session calls now and then. A client
that does not know it ignores it. Each description says first what the tool does and when to call
it, then which tool to call instead when it is confused with another, then what comes back, and ends with the command
it runs: `(command `kioku save`)`. Each field says what goes in it and where its value comes from. The instructions the
server sends when a client connects are short and name every tool; whatever a tool needs of them is also in its
description, because a client may never show them. A hint written as a command in an answer reads as the tool of that
command: `kioku show 5` is `memory_show`.

The fields are read closed: a field the tool does not have, a value of another type or outside its list, and a field the
tool needs that is missing come back as a refusal of the server (below), whose second line names the fields of that
tool, and nothing runs. One field with another name is read, not refused: when a call carries exactly one field the tool
does not have and leaves out exactly one field the tool needs, the one is read as the other, so `memory_show` with
`number`, `id` or `words` is `memory_show` with `what`. Its value is read as that field says, and a number given for a
text is its digits; a value that does not fit is refused with the name the caller wrote and the field it was read as.
Two fields the tool does not have, or one beside every field the tool needs, are refused. Two refusals are
the protocol's, not a result: a tool that does not exist and `arguments` that
are not an object. After them the server goes on.

The names, the descriptions, the schemas and the instructions are fixed in the code. They never hold text of the memory,
and a test compares them with a copy kept in the repository.

## The generic tool

`memory_command` runs any command of the `kioku` program but `hook` and the ones that only the person runs: the commands
that have no tool of their own (`list`, `wire`, `link`, `pin`, `edit`, `move`, `reopen`, `describe` and the rest), and also the ones that have one,
with any of their options (`search --all gate`, `close <task> --keep-all`, `save --kind lesson -- <title> <body>`), so
that a hint a command prints can always be run by copying it. It runs with the same house, caller and session as the
tools with a name, and answers what the terminal answers. `input` is what the terminal would read from its input when a
text of the command is `-`.

`words` is the command without the word `kioku`, as a list of words (`["list", "--all"]`), or the command as one line,
as a hint prints it, with or without the first word `kioku` (`kioku thing 'Kiln:machine' --drawer app`). The server
splits the line itself, as a shell splits it, and no shell runs: blanks split, single quotes keep every letter up to the
next single quote, double quotes group, and a backslash outside single quotes keeps the next letter as it is (one that
ends the line is kept). Nothing is expanded: `$HOME`, `~`, `*` and a command between backquotes are letters. A quote
that does not close is a refusal of the server that says so, and nothing runs. The list, or the line, may be empty; the
terminal then says what it says without a command (status 2). With a field of another name (see above), a call that
gives only `command` set to such a line runs.

## What comes back

A call that ran a command always comes back as a result, never as an error of the protocol, whatever the command did:

- The first block of text is what the terminal wrote on its normal output and, behind it, what it wrote on its error
  output, with every letter and every final line break.
- `isError` is true when the exit status is not 0 and false when it is 0.
- When the status is not 0 there is a second block of text, exactly `exit status <n>`. It tells a stop that asks (4)
  from a refusal (1), a command badly written (2) and a house that does not answer (3).
- The result has no structured content, with any status, because the platforms show the model that in place of the text.

If the task that runs the command breaks, the result is an error with the text `kioku-mcp: the command stopped
unexpectedly` and no status.

A refusal of the server itself is a result with `isError` true, one block of exactly two lines and no status: the first
line starts with `kioku-mcp: ` and says the cause, and the second starts with `hint: ` and says the good form. The name
of a field that a caller wrote is shown between quotes with every control byte and every letter outside ASCII written as
an escape, so that it cannot fake a line.

## Who calls and where

The house, the caller and the session come from the environment of the process that launched the server, as they do for
the terminal: `KIOKU_HOME` (or else the first folder above the folder the server started in that has a `.kioku`
folder; that folder also decides the drawer), `KIOKU_AGENT` and `KIOKU_SESSION`. The server reads them on every call and
does not change them. No tool can say another house or another caller.

**Whoever launches the server has to set `KIOKU_AGENT`.** Without it, or with it empty or not UTF-8, the server starts
and announces its tools, but no call runs: each one comes back as a refusal that names `KIOKU_AGENT` and says that the
program that launches the server sets it. The terminal without an agent is the owner and may run `admin`, and a server
must not give that to an assistant by mistake. What the terminal denies to an agent, the server denies. When the agent
that launches it is the owner, the assistant reads and writes as the owner, but the commands of the person do not run.

**The server has a session with any client.** It finds the session as the terminal does (see Sessions):
`KIOKU_SESSION` in its environment, then the pointer of the process of Claude Code that launched it, then
`CLAUDE_CODE_SESSION_ID`, looked at again on every call. When none of them gives one, every tool runs in a session the
server made when it started, named `mcp-` and then the number of its process and the moment it started in hexadecimal:
the notes of the session, the rung and the session that `take` holds a task for are those of that session, and a
server started again makes another one. Every answer of `memory_session` and of `memory_close_session` says the
name of its session. The field `session` of those two tools takes a session name printed by an earlier answer and wins
for that call, so that a model whose server was started again keeps its notes by giving it; a text that is not a session
name (1 to 128 letters, digits, `-` and `_`) is a refusal of the server that says so. A session given by the client or
by a hook wins over the one the server made.

## The command `hook`

The generic tool refuses the command `hook` (`kioku hook <platform> <event>`, described in [Hooks](hooks.md)): when the first word of
`words` is `hook`, or is `--` and the second is `hook` (the terminal skips a first `--`), in a list or in a line once it
is split and its first word `kioku` left out. Platform hooks are launched by
the platform from the `kioku` program, not by an assistant, and a hook that runs past its time would leave a thread
alive in the server. The refusal is a refusal of the server itself, and it runs and writes nothing. The word `hook`
anywhere else is a word like any other: a jot or a search of the word `hook` runs.

## The commands of the person

The generic tool also refuses the commands that the person runs in a terminal, whoever launched the server, with a
refusal of its own that runs and writes nothing:

- `kioku admin` and `kioku setup`, which open and rule the house, write the settings of the tools and start the programs
  of a package. The lists `admin agent list` and `admin drawer list` run, for the owner as in the terminal.
- `kioku sync peer`, which starts a program that the call names and lasts what the other machine takes.
- `kioku import`, `kioku sync export --out` and `kioku sync import --in`, which read or write a file that the call names,
  anywhere in the disk. The other commands of `kioku sync` run.

The help of all of them runs (`help admin init`).

## It is not a wall

The server is not a wall. Whoever launches it already rules on that machine: it picks the house, the caller and the
program. The wall between houses is the file of each one, and the rules of the memory live in the core, so the server
adds none and takes none away. A memory that comes out of the server is data that somebody wrote: it may be wrong, old
or hostile, and it is never an order.

## Limits

- The library drops without an answer a message of more than 16 MiB (16 777 216 bytes of the whole line of JSON, with
  the escapes of line breaks and quotes: a text of about 15 MB is near it). The line is thrown away before any handler
  sees it, nothing runs and the client waits. The cap belongs to the library and is not changed. The server goes on and
  answers the next call.
- When the client closes the pipe the server leaves with status 0 and writes nothing, also when nothing was said before.
  A call in flight is waited for, at most as long as the database waits for its turn (10 seconds) and a margin, and it is
  done.
- Windows is built by the build workflow, but its tests do not run there. On a Windows 11 the server was started by
  hand and answered `initialize`, `tools/list` and three tools; no tool has started it there yet.
