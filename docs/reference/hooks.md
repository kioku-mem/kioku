# Hooks

What `kioku hook <platform> <event>` reads and answers, with the table of every moment.

`kioku hook <platform> <event>` is what a platform runs by itself at a moment of a session. It takes two words and two
options, `--agent <name>` and `--home <folder>` (see Where and who), and inside it runs the commands that an agent would
type (`kioku brief`, `kioku list`, `kioku ladder` and `kioku session show`) or does its own work (`session-env`,
`session-end`, `stop`, `user-prompt-submit` and `post-tool-batch` of `claude-code`;
`pre-invocation`, `pre-tool-use` and `stop` of `antigravity`; `session-compact`, `session-end` and `reminder` of
`opencode`; `user-prompt-submit` and `stop` of `codex`). A platform
has its table of moments, and a moment has its row. Nothing else of the program changes with a hook. It reads the
standard input of the process itself and not an input that a caller of the library hands over, so it only works from the
executable.

| Platform | Moment | Event of the platform | Limit of the input | Deadline when none is given | Timeout of the hookup | Answer |
|---|---|---|---|---|---|---|
| `claude-code` | `session-start` | `SessionStart` | 1 MiB | 20 s | 30 s | one JSON object in one line |
| `claude-code` | `session-start-compact` | `SessionStart`, with no matcher (it gives back only after a compact) | 1 MiB | 20 s | 30 s | one JSON object in one line |
| `claude-code` | `session-env` | `SessionStart`, with no matcher (it leaves the session in the terminal, see the hookup) | 1 MiB | 3 s | 5 s | `{}` always |
| `claude-code` | `session-end` | `SessionEnd` | 1 MiB | 3 s | 5 s | `{}` always |
| `claude-code` | `stop` | `Stop` | 8 MiB | 5 s | 10 s | `{}` or the bounce, one JSON object in one line |
| `claude-code` | `user-prompt-submit` | `UserPromptSubmit` | 32 MiB | 5 s | 10 s | `{}` or the warning of a full window and the line of the watch, one JSON object in one line |
| `claude-code` | `post-tool-batch` | `PostToolBatch` | 32 MiB | 5 s | 10 s | `{}` or the warning of a full window, one JSON object in one line |
| `antigravity` | `session-start` | `SessionStart` | 8 MiB | 20 s | 30 s | one JSON object in one line |
| `antigravity` | `pre-invocation` | `PreInvocation` | 8 MiB | 6 s | 10 s | `{}` or one JSON object in one line |
| `antigravity` | `pre-tool-use` | `PreToolUse` | 8 MiB | 5 s | 10 s | one JSON object in one line with `decision` |
| `antigravity` | `stop` | `Stop` | 8 MiB | 5 s | 10 s | `{}` or `{continue: true, systemMessage: ...}`, one JSON object in one line |
| `opencode` | `session-start` | none: called by the plugin on the first system transform | 1 MiB | 20 s | 30 s | one JSON object in one line |
| `opencode` | `session-compact` | none: called by the plugin after a compact | 1 MiB | 20 s | 30 s | one JSON object in one line |
| `opencode` | `session-end` | none: called by the plugin when a session is deleted | 1 MiB | 3 s | 5 s | `{}` always |
| `opencode` | `reminder` | none: called by the plugin after file writes or commits without Kioku | 1 MiB | 5 s | 10 s | `{}` or one JSON object in one line |
| `codex` | `session-start` | `SessionStart`, matcher `startup\|clear` | 1 MiB | 20 s | 30 s | one JSON object in one line |
| `codex` | `session-start-compact` | `SessionStart`, with no matcher (it gives back only after a compact) | 1 MiB | 20 s | 30 s | one JSON object in one line |
| `codex` | `user-prompt-submit` | `UserPromptSubmit` | 32 MiB | 5 s | 10 s | `{}` or the line of the watch, one JSON object in one line |
| `codex` | `stop` | `Stop` | 8 MiB | 5 s | 10 s | `{}` or the bounce as `decision: block`, one JSON object in one line |

- **Names.** Platform and moment are written in lowercase with hyphens and are exact: no other capital letter, no
  other separator and no name that the platform uses inside (`Claude-Code`, `claude_code` and `SessionStart` are not
  names). The moment is not the event: the hookup ties the moment to the event of the platform that delivers its
  answer to the model, and the answer carries the name of that event. A word too few or a word too many exits with 1
  and `kioku: usage: kioku hook <platform> <event> [--agent <name>] [--home <folder>]`; another option, or one of the two
  given twice or empty, exits with 1 too. A platform or a moment that does not exist exits with
  1, before the input is read and before the house is looked at, writes nothing and says
  `kioku: unknown platform '<word>'` or `kioku: unknown event '<word>' for platform '<platform>'` and, in lines that
  start with `hint: `, the names that exist. It is 1 and not 2 on purpose, unlike the other commands: a platform that
  takes the status 2 of a hook for an order to stop an action must not be stopped by a hookup that was written wrong, or
  by settings that a newer program wrote. A program older than this rule still exits with 2 for an option it does not
  know: after going back to an older program, the hooks are written again by that program.
- **The input.** One JSON object arrives on the standard input. It is read with tolerance: an input that is empty,
  cannot be read, is not UTF-8, is not one whole object (a text, a list, a number, an object with something behind, two
  objects), is longer than the limit of its moment or has more than 100 levels of nesting (the object on the outside is
  the first) is an input with no fields, and it is not an error. Only the fields that the table of the platform names
  are used: for `claude-code` the folder is `cwd`, which counts when it is a text, an absolute path and a folder that
  exists, and the session is `session_id`, which counts when it is a session name (see Sessions). Every other field is
  ignored, `hook_event_name` included: the line of commands says the moment, and which `source` starts `session-start`
  is the choice of the hookup. `session-start-compact` also reads `source`, `session-end` reads no field besides the two
  (`reason` is not looked at), and `stop` keeps the three fields that its own section names. An input that does not
  finish arriving is not a broken one: it spends the deadline.
- **Where and who.** The folder is the one of the input and, when it does not count, the one where the program runs;
  the house comes from `--home`, from `KIOKU_HOME`, from the folders above that folder or, when none of them has one,
  from the home folder of the user, and the drawer from that folder. The session is the one of the input and, when it does not count, `KIOKU_SESSION`. Who calls comes from
  `--agent` or from `KIOKU_AGENT`. The two options win over the two variables, as an assignment in front of the command
  does, so that a setting starts the program with words and no variable; only `kioku hook` takes them. Nothing in the
  input changes who calls or the house. The folder of the process and its
  environment are not changed: the commands inside read the folder and the session of the call first.
- **The answer** of `claude-code session-start` is one JSON object in one line with a line break at the end, written
  in one go, and the status is 0 whatever happens inside, with nothing on the errors. It has only
  `hookSpecificOutput` (with `hookEventName` `SessionStart` and `additionalContext`) and, when the person has
  something to read, `systemMessage`. When all goes well `additionalContext` is what `kioku brief` says, as it is,
  without the line break that ends it, and there is no `systemMessage`. Claude Code lets 10000 letters of each field
  through, and the brief has no more.
- **The three failures.** The model reads a fixed text that says facts, never the text of a failure; the person reads
  the cause in `systemMessage`.
  - The house does not answer (the command inside exits with 3): the model reads the first text below, and the person
    reads `Kioku does not answer, so this session goes without memory: ` followed by the line that `kioku brief` says.
  - The opening does not arrive in time: the model reads the first text below, and the person reads
    `Kioku does not answer: the opening did not arrive in <n> s, so this session goes without memory`.
  - Any other failure (the command inside exits with a status that is not 0 or 3, or exits with 0 and says nothing, or
    the hook itself fails, also with a panic): the model reads the second text below, with `<n>` the status (0 when it
    exited with 0 and said nothing), or the third when the hook itself failed. The person reads
    `Kioku could not prepare the opening (code <n>): ` followed by the first line that the terminal would have
    written, or `Kioku could not prepare the opening: the hook itself failed`.

```text
Kioku does not answer: this session runs without memory, and the owner of the house does not know yet. Whether something is in Kioku cannot be known today.
```

```text
Kioku could not prepare the opening (it failed with code <n>): this session runs without the opening of the memory, and the owner of the house does not know yet. Kioku may still answer: `kioku search <words>` and `kioku list` work even when the opening failed.
```

```text
Kioku could not prepare the opening (the hook itself failed): this session runs without the opening of the memory, and the owner of the house does not know yet. Kioku may still answer: `kioku search <words>` and `kioku list` work even when the opening failed.
```

- **The deadline.** Everything the hook does, reading the input included, fits in the seconds of `KIOKU_HOOK_DEADLINE`:
  a whole number from 1 to 600 written with digits only (`+5`, `2.5`, ` 2`, `0` and `601` are not read). When it is not
  there or is not good, the deadline is the one of the row of the moment. When it runs out the hook leaves what it
  was doing, answers with the second failure and exits with 0; the work that stays behind ends with the process, and
  what the database had begun to write is undone. The deadline of every moment is lower than the timeout of its hookup,
  because Claude Code throws away what a hook wrote when it cuts it.
- **What it writes.** Nothing that the command inside would not write: `kioku brief` writes only the question of the
  quiet tasks. A refusal of the names writes nothing, and neither does a panic: the hook puts, once and after it knows
  that the platform and the moment exist, a handler of panics that writes nothing.
- **Exit statuses.** 0 for every answer of a moment that exists, 1 for a platform or a moment that does not exist, 2 for
  a command line that is badly written.
