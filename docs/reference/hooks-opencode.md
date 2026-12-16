# The platform `opencode`

What the one moment of OpenCode reads, does and answers.

OpenCode does not run a command at a moment: it loads plugins. The hook is a plugin of one file (see Hookup) that runs
`kioku hook opencode session-start` once for each session. The platform has one moment, `session-start`. Every other name
(`session-start-compact`, `session-end`, `stop`, `user-prompt-submit`, `post-tool-batch`, `pre-invocation`) is refused as
for any platform: status 1, `kioku: unknown event '<word>' for platform 'opencode'` and, in `hint: ` lines, the name that
exists. The name `opencode` is also in the `hint: ` lines of a platform that does not exist.

- **The input.** The folder is the field `cwd` and the session is the field `sessionID`; both are read as for
  `claude-code` (the folder counts when it is a text, an absolute path and a folder that exists; the session counts when
  it is a session name, and if not `KIOKU_SESSION` is used). Every other field is ignored. The limit of the input is 1 MiB.
- **The answer** is one JSON object in one line, written in one go, with status 0 whatever happens inside and nothing on
  the errors. It has `additionalContext`, which is what `kioku brief` says for the folder of the input, as it is and
  without its last line break, and, only when the person has something to read, `systemMessage`. It has no other field and
  no `hookSpecificOutput`. The plugin does not use `systemMessage`: it has nowhere to show it to the person.
- **The three failures** are those of `claude-code session-start`, with the same fixed texts for the model (the first one
  is the constant of the program that is copied in [Hooks](hooks.md)) and the same notices for the person, in the same two
  fields.
