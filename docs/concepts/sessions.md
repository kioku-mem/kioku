# Sessions

What a session is, where it comes from, and the notes it keeps until it is closed.

A session is one run of an agent. Whoever launches the program gives the session in `KIOKU_SESSION`: 1 to 128
letters, digits, `-` and `_`. The program never makes one up. It takes the session from the first of these that
gives one:

1. The session of the call: the `session_id` of the input of a hook, when it is a session name.
2. `KIOKU_SESSION`, when it is set and not empty. A value that is not a session name is refused; it is not skipped.
3. The pointer of Claude Code. The hook `session-start-compact` runs on every start of a session of Claude Code
   (`startup`, `resume`, `clear`, `compact` and `fork`) and leaves in the house one private file,
   `<house>/.kioku/session/process/<pid>`, for the process that launched it, with that start time and the `session_id`
   of its input. A command reads the file of the process that launched it. That process is the first one above the
   command that is not a shell (`sh`, `bash`, `dash`, `zsh` and the like), so a hook, a command of the terminal of the
   agent and the server of the tools all name the process of Claude Code. A pointer counts only while a process with
   that number and that start time is alive, and writing one takes away the pointers of processes that are gone. This
   way the server, which keeps the environment it started with, follows the session after a `/clear`. On Linux the process
   table is read from `/proc`; on macOS it is read from `/bin/ps` (UTC `lstart`, parent PID and command name); on other
   systems (such as Windows), nothing is written and nothing is read. The moments `session-start` and `pre-invocation` of
   Antigravity leave the same pointer, from the process of the chat to its `conversationId` (see The platform
   `antigravity`).
4. `CLAUDE_CODE_SESSION_ID`, which Claude Code gives to its hooks, to the commands of its terminal and to the server of
   the tools, when it has the shape of a session id of Claude Code: 32 hexadecimal digits in groups of 8, 4, 4, 4 and
   12 joined by `-`.

With none of them the `session` commands exit with 2 and say that `KIOKU_SESSION` is not set, and every other command
works as always and writes nothing about a session.

- The notes of a session are one private file, `<house>/.kioku/session/<session>.json` (the folder is mode 700 and the
  file 600), outside the database. They hold 8 lines at most: an agreement or a pending item, each with a key of 24
  letters at most (kept in lowercase) and a text of 200 letters at most on one line. The rung takes no line.
- The same key replaces the line and the answer says `was:` with the old one. A ninth line is refused and says how to
  make room with `kioku session drop`.
- Every answer names its session. `agree` and `pending` answer `noted <key> | <agreement or pending> | <n> of 8 |
  session <session>` (`changed` in place of `noted` when the key replaces a line), and the first line of `drop` is
  `dropped <key> | <n> of 8 | session <session>`; `show` and `close` begin with `session <session>`.
- A text that does not fit exits with 2. The refusal says how many letters the text has and the most that fit, and
  gives the same command again, ready to run, with the text cut at its last whole word that fits (at the first 200
  letters when no word ends there) and put in single quotes for the shell:

```text
kioku: the text does not fit (<n> letters, 200 at most): say it shorter, or run it again cut at its last whole word that fits:
kioku session pending <key> '<the text, cut>' --from <who>
```
- `kioku session close` asks before it archives. It lists, numbered, what the session leaves open, each with the
  command that settles it:
  - every pending line, with `kioku open --why 'left to check at the end of a session' -- '<text>'` to make it a task
    and `kioku session drop <key>` to take it out;
  - the task the session holds (its rung) when it is active, the caller holds it and the caller wrote nothing on it
    since the session began, with `kioku note <task> '<where it stands>'` and `kioku park <task> --note '<where it
    stands>'`. The session began at its first take in the database or, when it took nothing, at the take that made the
    task active. A note and a memory that is not an agreement count as written; a task that was parked or closed is
    no longer held, so it is not open.
  While one of these is there it archives nothing, its last line is `then run kioku session close again` and it exits
  with 4, the status of a command that stopped to ask. Under the heading `told, it does not stop the close:` it also
  tells each agreement that is not kept as a memory of a task and dies with the session, with the command that keeps it
  (`kioku session agree <key> '<text>'` with a task taken), and when the database does not answer it says so in one line and
  only the pending lines stop the close. An agreement that another session changed, or whose task was closed, was kept and is
  not told. With nothing open it archives. The first line of a stop:

```text
session <session> | not archived: <n> things are open
```
- The hook `session-end` of Claude Code archives the notes by itself, without the list: when Claude Code closes there is
  nobody left to ask. No command of an agent reaches that path.
- The notes are written whole to a temporary file and renamed, under a lock, so two runs at once do not mix. A file
  that cannot be read is moved aside as `<session>.damaged-<stamp>-<n>`, the answer says where, and the notes start
  again; when it cannot be moved aside, the command stops and says so. `kioku session close` moves the file to
  `archive/`; any `session` command in the same session restores it.
- A session is alive when its file exists and was written less than 24 hours ago. Reading does not renew that time;
  writing, and restoring from the archive, do.
- An agreement of an agent is also kept as a memory of the kind `task` of the task the session holds (not a decision), with the
  title `Session agreement: <key>`. It belongs to the task and not to the session: the same key said by the same agent in
  another session of the task is the same agreement. Changing it replaces that memory with the reason `The agreement
  changed`; saying the same again writes nothing. A title of an older program, which ends with ` (<first 8 letters of the
  session>)`, is the same agreement too, and the next change replaces every one of them with one. `kioku take` and `kioku
  ladder` show the agreements of the task, so the next session and a chat that was summarized find them, and closing the
  task archives them. An agreement is a word that was
  dictated, so it never goes through the door of `save --task`: two agreements with alike texts are both saved. With
  no task taken the answer says the agreement dies with the session. A worker keeps the line in the file only.
- The rung is the task the session is on. `kioku take` and `kioku move` fix it: the task taken or moved is the rung
  until another take or move. `park`, `note`, `edit` (but not `edit --for`), `open` and a save with `--task` only touch
  it: they set it when there is none and never move a fixed one. `close`, `reopen`, `stuck`, `pin` and `idle` do not
  note it. An idea, the parent of the ideas and an area are never a rung: saving a memory in an area or leaving it a note
  does not note it, and a session that only touches an area has no rung. `edit <task> --for <agent>` lets go of the rung of the
  session that handed the task over when the rung was that task, and says `rung none | <task> went to <agent>`; the
  rung of another session stays as it was. The rung cannot fail a command: when it cannot be kept, the command goes on
  and prints a `note:` line.
- Taking is tied to the session. A task taken in session A is refused to session B of the same agent with the way
  forward (`kioku take <task> --relay`), unless A is dead (closed, or not written for 24 hours), and a take from the
  session that holds it says `you already hold` and writes nothing. A take parks the other active tasks of the agent in
  the drawer, except the ones held by another live session and the ideas (taking an idea parks nothing). A task taken
  with `--relay` leaves one event, shown in the history as `taken | relayed from another session`. The database keeps
  one active task for each agent, drawer and session, and a take with no session counts as one more session; an idea
  does not count for that rule.
