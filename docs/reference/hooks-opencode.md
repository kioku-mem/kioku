# The platform `opencode`

What the four moments of OpenCode read, do and answer.

OpenCode does not run a command at a moment: it loads plugins. The hook is a plugin of one file (see Hookup) that runs
`kioku hook opencode <moment>` when the moment comes. The platform has four moments: `session-start`, `session-compact`,
`session-end` and `reminder`. Every other name (`session-start-compact`, `session-env`, `stop`, `user-prompt-submit`,
`post-tool-batch`, `pre-invocation`) is refused as for any platform: status 1,
`kioku: unknown event '<word>' for platform 'opencode'` and, in a `hint: ` line, the four names that exist. The name
`opencode` is also in the `hint: ` lines of a platform that does not exist.

- **The input.** The folder is the field `cwd` and the session is the field `sessionID`; both are read as for
  `claude-code` (the folder counts when it is a text, an absolute path and a folder that exists; the session counts when
  it is a session name, and if not `KIOKU_SESSION` is used). `reminder` also reads `writes`, `commits` and `since`. Every
  other field is ignored. The limit of the input is 1 MiB in the four moments.
- **The answer** is one JSON object in one line, written in one go, with status 0 whatever happens inside and nothing on
  the errors. It has `additionalContext`, the text for the model, and, only when the person has something to read,
  `systemMessage`; or it is `{}` when the moment has nothing to say. It has no other field and no `hookSpecificOutput`.
  The plugin does not use `systemMessage`: it has nowhere to show it to the person.

| Moment | When the plugin runs it | Deadline | Wait of the plugin |
| --- | --- | --- | --- |
| `session-start` | the first call to the model of each session | 20 s | 30 s |
| `session-compact` | the first call to the model after each compact | 20 s | 30 s |
| `session-end` | when a session is deleted, without waiting for it | 3 s | 5 s |
| `reminder` | a call to the model after work was written without Kioku | 3 s | 5 s |

## `session-start`

`additionalContext` is what `kioku brief` says for the folder of the input, as it is and without its last line break.
The three failures are those of `claude-code session-start`, with the same fixed texts for the model (the first one is
the constant of the program that is copied in [Hooks](hooks.md)) and the same notices for the person, in the same two
fields.

## `session-compact`

The ladder of the session (not for a worker) and the notes of the session, as `claude-code session-start-compact` gives
them after a compact: the same text in `additionalContext`, the same notices in `systemMessage`, and the same fixed texts
when the deadline runs out or the hook itself fails. The plugin calls it only after a compact, so the moment reads no
field that says how the session started. Without a session, or with no house, the answer is `{}`; a worker with no notes
also gets `{}`.

## `session-end`

The notes of the session are filed away, as `claude-code session-end` files them, and the answer is always `{}`: with no
session, no notes, no house or a broken input nothing happens and nothing is said.

## `reminder`

The plugin counts, for each session, the files that the agent wrote (the tools `write`, `edit`, `patch` and
`apply_patch`) and the commits that it made (a `git commit` in the tool of the terminal) since its last call to Kioku (a
tool of the server `kioku` or a `kioku` command in the terminal), and sends that count as `writes` and `commits`, with
`since`, the milliseconds since 1970 when the count began. The moment speaks when the count is 5 files or 1 commit, the
caller is an agent that writes in the house (not a worker), and the caller wrote nothing in the house at or after `since`:
no entry of the history, no change of the map and no write of the notes of the session. Without `since` it looks back 30
minutes. A count that is not a whole number that is not negative is 0. Then `additionalContext` is one text that begins
with `Kioku reminder:` and says what was done:

```text
Kioku reminder: since the last Kioku command this session changed 5 files, and nothing was written in Kioku since then. A decision, a correction or a step of a task that this work settles can be kept with `kioku save`, `kioku edit` or `kioku move`; `kioku ladder` shows the ladder.
```

In every other case, and in every failure, the answer is `{}`. The moment writes nothing in the house.
