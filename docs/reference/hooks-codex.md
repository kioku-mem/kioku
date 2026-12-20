# The platform `codex`

What the four moments of Codex read, do and answer, and what is measured of them.

Codex runs a hook as a line of shell from `hooks.json` and gives it one JSON object on the standard input. The platform
has four moments here, and the four exit with 0 whatever happens inside. The names are exact; `session-env`,
`session-end`, `post-tool-batch`, `pre-tool-use` and `post-tool-use` do not exist for `codex`, and a name that does not
exist is refused as for any platform (1, `kioku: unknown event '<word>' for platform 'codex'` and the four names that do
exist in `hint: ` lines).

- **The input.** Codex gives the same names of fields as Claude Code: `cwd` (the folder), `session_id` (the session: it
  counts when it is a session name, and if not `KIOKU_SESSION` is used), `transcript_path` (the path of the record of the
  session, absolute or beginning with `~/`), `source` (`session-start-compact`), `prompt` (`user-prompt-submit`) and
  `stop_hook_active` (`stop`). Every other field is ignored, also `turn_id`, `model`, `permission_mode`,
  `hook_event_name` and `last_assistant_message`; who calls and the house come from `--agent` and `--home` on the command
  line. The limits of the input are the ones of the table of Hooks: 1 MiB at the start, 32 MiB when the person writes
  and 8 MiB at the close of a turn.
- **The answer** is one JSON object in one line, written in one go: `{}`, or
  `{"hookSpecificOutput":{"hookEventName":"<event>","additionalContext":"<text>"}}` for `SessionStart` and
  `UserPromptSubmit`, with `systemMessage` next to it only when the person has something to read, or
  `{"decision":"block","reason":"<notice>"}` for `Stop`.

| Moment (`kioku hook codex ...`) | Event of Codex | Matcher | Limit of the input | Deadline | `timeout` |
|---|---|---|---|---|---|
| `session-start` | `SessionStart` | `startup\|clear` | 1 MiB | 20 s | 30 |
| `session-start-compact` | `SessionStart` | none | 1 MiB | 20 s | 30 |
| `user-prompt-submit` | `UserPromptSubmit` | none | 32 MiB | 5 s | 10 |
| `stop` | `Stop` | none | 8 MiB | 5 s | 10 |

## `session-start`

When a session starts or is cleared, the hook runs `kioku brief` in the folder and the session of the input, and the
model reads the opening in `additionalContext`, as with `claude-code`: the same text, the same three failures and the
same text when the house does not answer.

## `session-start-compact`

It runs on every start, with no matcher. It leaves the pointer from the process of the session to the session of the
input (see Sessions), so that a command that the agent runs in its terminal finds the session by itself. When `source`
is `compact`, it gives back the ladder (`kioku ladder`) and, behind it, the notes of the session
(`kioku session show`), as `session-start-compact` of `claude-code` does; for any other start it answers with the event
and no context.

## `user-prompt-submit`

The watch. When the person says something that sounds like a correction or a decision, or fifteen messages of the
person pass, and the caller wrote nothing in the house since then, the answer carries one line for the model alone; in
every other case, and in every failure, the answer is `{}`. It follows the watch of `claude-code` and shares its pieces:
whether something was written is asked to the house, and the phrases are the files `corrections` and `decisions` of the
folder `watch` of the house. The message that has just arrived comes in `prompt` and counts first. The record of Codex
is read from its end only to count the messages of the person before it: a line whose `payload` is a `message` of the
role `user`, with the blocks of text that Codex marks as coming from the user (or, with no mark, the blocks that do not
begin with `<` nor with the instructions of `AGENTS.md`). A message counts once the agent answered after it, so the
message of this turn is not counted twice. The look back ends at the last write of the caller, at a compact (a line of
the type `compacted`) and at a line of the watch, which rests for fifteen messages. A record in another form, or one that
cannot be read, gives no message and changes nothing else.

```text
Kioku watch: <n> messages of the person since your last write in Kioku (<what>, <time>). These may hold a correction or a decision: "<quote>"; "<quote>". What a later session will need is saved with `kioku save`, or with `kioku session agree` when it is how you work together now.
```

```text
Kioku watch: <n> messages of the person and no write of yours in Kioku since this session began (<time>). What a later session will need is saved with `kioku save`, or with `kioku session agree` when it is how you work together now.
```

## `stop`

When the agent closes a turn, the hook reads the turn in the record of Codex and bounces once when work was written and
no order of Kioku moved the ladder, with the same notice as `stop` of `claude-code`. The turn is what follows the last
message of the person. The work written is each file that an `apply_patch` names (`*** Add File:`, `*** Update File:`,
`*** Delete File:` and `*** Move to:`, made absolute from the folder of the call) and each file and commit of a command
of `exec_command`, `shell_command` or `shell`, read by the same reader of commands as the record of Claude Code. An order
of Kioku is a command that runs `kioku`, or a call of a tool of the server `kioku`. A call whose output says a status
that is not 0, or that a hook of Codex blocked, gives no order, and a patch that failed wrote nothing; a command that
failed may have written before it failed, and its files count, as in the record of Claude Code. Codex has no context for
`Stop`: the bounce is
`decision: block` with the notice as its `reason`, which Codex hands to the model as the next prompt. When
`stop_hook_active` is `true`, the turn is already the one of a bounce and the answer is `{}`.

## What the hookup sets, and what is measured

The hookup (see Hookup) sets the line `"<executable>" hook codex <moment> --agent <agent> --home "<house>"` on Linux and
macOS, and the same line after `call ` on Windows (without `--home` when the house is the home folder of the user), in
`~/.codex/hooks.json` (`$CODEX_HOME/hooks.json`), with the matcher and the `timeout` of the table above. The server goes
in the block of TOML at the end of `config.toml`, and `memories = true` under `[features]` turns to `false`. Codex
receives the instructions of Kioku from the server `kioku-mcp` and the brief from `SessionStart`, so Kioku writes no
paper: nothing goes in `rules/`, and the `AGENTS.md` of the user is only read, to warn when it names another memory, and
is never written. Codex runs a new or changed hook only once the person trusts it with `/hooks`.

Measured with `codex-cli 0.179.0` on Linux: `features.hooks` is stable and on; `SessionStart` and `UserPromptSubmit`
fire from `~/.codex/hooks.json` with the fields above and take `hookSpecificOutput.additionalContext`; the instructions
of the server `kioku-mcp` reach the model. A file `.md` in `rules/` does not reach the model: that folder holds only the
rules of commands (files `.rules`). `model_instructions_file` replaces the base instructions of Codex, and
`developer_instructions` is a key of the top level of `config.toml`, which a block at the end of the file cannot hold
safely; Kioku uses neither.

Not measured with Codex: the opening and the ladder after a real compact, the line of the watch reaching the model, the
bounce of `stop` (the documentation of Codex gives `decision: block` with a `reason` for `Stop`, and no
`additionalContext`), the form in which the record keeps what a hook added, macOS and Windows.
