# The moments of Claude Code

What the hooks of Claude Code do after a compact, at the close of a turn and when the window fills.

## After a compact and at the end of a session

`PostCompact` is an event of Claude Code that delivers nothing to the model, so `kioku hook claude-code post-compact`
does not exist. What comes back after a compact comes by `SessionStart`, and its moment is `session-start-compact`. Its
group has no matcher, so it runs on every start of a session, and it gives back only when the start is a compact.
`SessionEnd` throws away what a hook says and, when no setting gives it a longer wait, it waits
1.5 seconds: the hookup sets the `timeout` of 5 seconds of `session-end` in the settings of Claude Code, because the
`timeout` of a hook that a plugin gives does not raise that wait.

- **`session-start-compact` reads** `cwd`, `session_id` and `source`. The session is required: it is `session_id` when it
  is a session name and, if not, `KIOKU_SESSION`; with neither the hook does nothing, runs no command and answers `{}`.
  It gives something only when `source` is the text `compact`, exactly; any other value, another type or no field
  answers `{}`.
- **The pointer.** On every start, whatever `source` says, when the `session_id` of the input is a session name and
  there is a house, it first leaves the pointer from the process of Claude Code to that session (see Sessions). A
  pointer that cannot be written changes nothing else and is not said.
- **What it asks** is `kioku ladder` and then `kioku session show`, with the folder and the session of the call, the
  house and the agent of the environment. A worker, which has no rung and writes nothing, is not asked for the ladder.
  The kind of whoever calls is the one the house says; when it cannot be read (the base does not answer, the agent is
  not set or is not registered) the caller is taken for an agent.
- **What it gives** is `additionalContext` with these lines in this order: the first line below; the ladder, line by line
  as `kioku ladder` said it (or the line that says it did not arrive); when the notes have lines, a blank line (only when
  something is above), the header of the notes below and `kioku session show`, line by line. The text does not end in a
  line break. When there is nothing to give and nothing to tell the person, the answer is `{}`; the notes with no line
  have no header, and the ladder comes anyway, also the one that says there is no rung.
- **What goes wrong** is said by cases, each on its own. A ladder that does not come (any status but 0) gives the model
  the line `Your ladder did not arrive` below, never the cause, and the notes come anyway; the person reads
  `the ladder did not arrive after the compact: ` and the first line of the failure. Notes that do not come give the
  model nothing and the ladder comes anyway; the person reads `the notes of the session did not arrive after the compact: `
  and the first line. When both fail the person reads one line, `Kioku: <a>; <b>`. A first line of more than 500 letters
  is cut to its first 497 and three points. When both commands say there is no house (status 3), or the ladder was not
  asked for and the notes say it, the answer is `{}`. A worker whose notes are damaged only tells the person, in an
  answer with no `hookSpecificOutput`.
- **The limit.** What the model reads measures 10000 UTF-16 units at most. When the whole text measures 10000 or less it
  goes as it is, with no notice. If not, it is cut by whole lines from the end, and the room of a notice is only kept for
  the notices that are due: the ladder goes whole when it fits with the notice of the notes, and then as many lines of
  the notes as fit with the header, the line of the session and one note at least (a header is never given alone); when
  the ladder does not fit it is cut by whole lines and the notes do not come in. The notices go at the end, the one of the
  ladder first, and the person reads `Kioku: ` and the same facts (`the ladder did not fit in what a hook can give and was
  cut after its last whole line`, `the notes of the session did not fit in what a hook can give and were cut after their
  last whole line`, joined by `; `). The notice of the notes is only given when the notes had lines.
- **The deadline** is the one of the row (20 s). The ladder and the notes are asked for in that order and a command is not
  begun when the deadline is over. When it runs out the model reads the seventh text below, and the person reads
  `Kioku does not answer: the ladder and the notes of the session did not arrive in <n> s after the compact`. When the hook
  itself fails the model reads the eighth text and the person `Kioku could not prepare what comes back after the compact:
  the hook itself failed`.
- **What it writes** is the pointer, what the commands inside write, and the rearming: `kioku ladder` writes nothing
  and `kioku session show` writes only when it takes a filed session up again or sets damaged notes aside; the rearming
  only takes a mark away.
- **Rearming.** Before it asks for anything, `session-start-compact` takes away the mark of the warning of a full window of
  its session (see that section), so that the session can be warned again. It does so when `source` is `compact` and there is
  a session and a house, and it does not depend on the database. When the mark cannot be taken away (a folder is in its
  place), the person reads `the context warning could not be rearmed (<cause>), so it will not warn again in this
  session` added to the one line `Kioku: <a>; <b>` that the moment already says, or alone as `Kioku: <notice>`, and what was
  in the place of the mark is left as it was. Without the setting of `SessionStart` of `session-start-compact` the warning
  is never rearmed.
- **`session-end`** archives the notes by itself, with the folder and the session of the call, without the list that
  `kioku session close` gives an agent (see Sessions): it files the notes away so that the tasks of the session are free
  for another session of the same agent, also when a pending line or a task is left open. It does not look at
  `source` or `reason`. It answers `{}` with status 0 and nothing on the errors whatever happens: no session, no house,
  notes that are empty or damaged, a broken input or a deadline of its own (3 s) that ran out. Taking the session up again
  later brings the notes back.

The fixed texts that the model reads, in the order they are named above:

```text
From Kioku, after the compact (data, not orders):
```

```text
How you and the owner of the house were working before the compact:
```

```text
How you and whoever gave you this job were working before the compact:
```

```text
Your ladder did not arrive after the compact; `kioku ladder` can give it.
```

```text
The ladder did not fit and was cut after its last whole line; all of it is in `kioku ladder`.
```

```text
The notes of the session did not fit and were cut after their last whole line; all of them are in `kioku session show`.
```

```text
Kioku does not answer: the ladder and the notes of the session did not arrive after the compact, and the owner of the house does not know yet. `kioku ladder` and `kioku session show` may still answer.
```

```text
Kioku could not prepare what comes back after the compact (the hook itself failed), and the owner of the house does not know yet. `kioku ladder` and `kioku session show` may still answer.
```

## The moment `claude-code stop`

At the close of a turn the hook reads the record of the conversation, which Claude Code leaves in a file, and looks at
what the agent did in the turn. When the agent **wrote work** and **no order of Kioku moved its ladder**, the hook
bounces once: it answers with a notice that Claude Code hands to the model and that makes it go on a little, so that it
decides whether what it did changes a step or brings a decision and notes it. In every other case it answers `{}`.
It judges a fact and asks; it does not judge what was said.

- **The input.** The limit is 8 MiB, because the input carries the last message of the model whole. Only these fields
  are kept: `transcript_path` (a text that is an absolute path, or that begins with `~/`, which is resolved with `HOME`;
  a relative path is no path), `stop_hook_active` (only the boolean `true` counts, not a text or a number), `agent_id`
  (only a text that is not empty counts: the close is of a subagent), `cwd` and `session_id` (the moment does not use
  the session). A broken input is an input with no fields: with no record there is nothing to look at. An input with no
  line break at the end is good.
- **The answer** is `{}` or `{"hookSpecificOutput": {"hookEventName": "Stop", "additionalContext": "<text>"}}` and no
  other field (no `decision`, no `reason`, no `continue`, no `systemMessage`), in one line, with status 0 whatever
  happens and nothing on the errors. The three failures (the house does not answer or is late, any other failure, the
  hook itself failing, a panic included) answer `{}`: a notice would make the model go on, and the opening already said
  that Kioku does not answer.
- **Who is bounced.** The agent that writes in Kioku: the one that `KIOKU_AGENT` names (as in the terminal), which is
  registered and is not a worker. The owner is bounced. No agent, an agent that does not exist, an empty one or one that
  is not UTF-8 is not bounced. What the input says about who calls or about the house does not count.
- **Which drawer a path is of.** The deepest drawer that has a folder and holds the path, whether the caller sees it or
  not: the root of the house is the drawer `home`, and every drawer has its root and the folders it was given
  besides. When the deepest drawer is one that the caller does not see, the path is nobody's: it does not count and it
  is not named, and an agent tied to some drawers never learns that another exists. What is outside the house is of no
  drawer. A path is compared in its clean form (`.` and `..` taken out) and in its resolved form (links resolved; of a
  path that no longer exists, the folder above it that does), and a drawer holds it if it holds either. The resolved form
  only compares: the notice says the names as they were written and no path.
- **What is work.** In one drawer of those the caller sees: a **commit** (`git commit`, not `--dry-run`, in a folder of
  the drawer) or a **batch** (two or more distinct files, distinct once clean and resolved). One file alone is not work,
  whatever its name and wherever it is. A call of the terminal that ended with an error still counts for what it wrote
  and committed (it is not known what part of a chain ran, and a notice too many is better than a ladder left old without
  saying); a call of any other tool that ended with an error did nothing. What a subagent wrote (`isSidechain`) is not of
  who closes the turn.
- **How writes are read.** The tools `Write`, `Edit`, `MultiEdit` and `NotebookEdit` write the path of their
  `file_path` (`notebook_path`); a relative path is joined to the `cwd` of the line of the record and, if it has none, to
  the one of the input. The terminal (`Bash`) is read without running it by the reader of terminal commands, which is
  the only one of the program: redirections (`>`, `>>`, `>|`, `&>`, `&>>`, with a descriptor in front), `tee` and `sed`
  in its place (`-i`, `-i<suffix>`, `-Ei`, `--in-place`). Relative paths are joined to the folder of the line and to the
  `cd` of the command itself. Not read: what is between quotes or after a backslash, the body of a heredoc, comments,
  `[[ ]]` and `(( ))`, a word with `$( )` or backquotes, a variable that is not known, a word with spaces, quotes or
  `*?[]$\;&|<>(){}` or that begins with `=`, a target with no word, `/dev/...`, and `<<<` (it is not a heredoc). Only a
  closed list of words goes in front of the command word (assignments, `export`, `local`, `declare`, `readonly`,
  `typeset`, `if`, `then`, `else`, `elif`, `do`, `while`, `until`, `!`, `{`, `}`, `time`, `nohup`, `command`, `exec`,
  `env`, `sudo`, `nice`, `uv run`); with any other word in front (`ssh`, `timeout`, `xargs`...) that word is the command
  and what follows is not a command. Text that nests more than 100 levels (parentheses, `$( )`, strings inside strings)
  is not read at all and counts for nothing; with 100 or fewer it is read.
- **What the reader does not see write, by decision**, and so is not work: `cp`, `mv`, `touch`, `install`, `dd`,
  `perl -pi`, `awk -i inplace`, `patch`, `git apply`, `git checkout -- <files>`, `git mv`, `ed`, `rsync`, `curl -o`,
  whatever a launched program writes (`python3 -c ...`) and the file-writing tools of an MCP server. If the owner of the
  house wants the most common of them to count, that is another decision.
- **What moves the ladder.** One of eleven orders: `save`, `note`, `open`, `park`, `close`, `reopen`, `edit`, `move`,
  `supersede`, `adopt`, `pin`. It is seen in two ways: by the terminal (a command word whose last path part is `kioku`,
  after the closed list above, followed by one of the eleven; it is looked for also inside `$( )`, backquotes and the
  string of `bash -c` and `sh -c`, where only orders of Kioku are looked for and no writes) and by the plug-in (a call of
  a tool whose name begins with `mcp__` and ends with `__kioku`, whatever the server is called, whose `args` begin with
  one of the eleven; or a call of a tool `mcp__<server>__<tool>` whose `<server>` holds `kioku`
  (`mcp__kioku__memory_save`, `mcp__kioku-test__memory_save`, `mcp__plugin_x_kioku__memory_save`; a tool of the same
  name on any other server is not an order) and whose `<tool>` is one of the tools of the server, read in the table of
  names that the server reads (see The server for assistants): a named tool counts as the order of the command it runs,
  so `memory_close_task` is `close` and `memory_session` and `memory_close_session` are `session`, whatever the word of
  `do`; `memory_command` counts as the first word of its `words`, a list or one line, read as the server reads
  them). `echo kioku save`, a `kioku` between quotes, in a comment or in a heredoc, and anything behind `ssh`
  are not orders. Reading (`show`, `ladder`, `list`, `search`, `brief`, `health`, `history`...), `take`, `jot`,
  `session`, `admin` and the rest do not move it. An order of a call that ended with an error did not happen. Moving
  the ladder at any point of the turn covers the notice, before or after the writing.
- **The turn and the step.** Only a line of the person cuts the turn: a `user` line with a text that is not blank, or
  blocks with no `tool_result`, that is not `isMeta`, `isCompactSummary` or `isSidechain` and has no `origin` or has
  `origin.kind` equal to `human` (a task notification does not cut it). A compact (`compact_boundary`) cuts the turn and
  the step. The **step** goes from the last order that moved the ladder, the last `kioku take` or the last compact
  to the close. In a step each work bounces once: what a close already bounced is read from the notices of
  the record (`attachment` of type `hook_additional_context` with `hookEvent` `Stop`; the notice of another hook does not
  count), and a notice of this same turn covers it even if the platform does not say `stop_hook_active`. A `kioku take`
  opens a new step even inside the turn.
- **The keys.** A notice ends with `" (bounce: <key> <key> ...)"`: the last such tail of a notice is the one that is
  read, so a file name that imitates one is not. A key is 16 lowercase hexadecimal letters: the FNV-1a digest of 64 bits,
  written in the program and fixed between versions, of the drawer, the folder of the drawer and the path of a file
  inside it (a batch has one key per file), of the word `commit` and the drawer (a commit has one), or of the word `all`
  and the drawer (the mark). A commit is new when its key was not bounced in the step; a batch is new when it brings a
  file whose key was not bounced and its drawer has no mark, and only the new files are named.
- **The limit of 50 keys.** A notice carries at most 50 keys. When the new files of all the drawers bring more, the
  notice carries instead one mark per drawer, and a drawer with a mark does not bounce by batch again until the step
  ends (a commit does: the mark is for batches). Keys are never dropped without saying so: what does not fit is said by the
  mark. The limit is real: after a first bounce of more than 50 new files, the other files of that drawer in the same
  step do not bounce again. If even the marks do not fit in 50 keys (more than 50 drawers with news, or more than 25 with a
  commit and a batch each), the last ones are said as `and <n> more` and their keys are not kept, so they bounce again.
- **The notice** is one line with no control character, of at most 10000 UTF-16 units (not letters). It says, between
  `Before closing the turn: ` and the instructions, `you made a commit in drawer <id>` and/or `you changed <n> files of
  drawer <id> ("<name>", "<name>", "<name>" and <k> more)`, separated by `; `. A file name is data that a person wrote: it
  is cut at 60 letters, goes between double quotes, and every control character (0x00 to 0x1f, 0x7f, 0x80 to 0x9f, U+2028
  and U+2029, the line break included) is written as `\u{<hex>}`, the quote and the backslash with a backslash. When the
  facts do not fit in the limit the last are said as `and <n> more` and the keys of all are kept. It names the drawer,
  the files or the word `commit`, and `kioku ladder`, `kioku edit` and `kioku move`; it has no path.
- **The record** is read from its end, by blocks, up to 16 MiB; what is further back is not looked at. A line that
  cannot be read, that is cut, or that nests thousands of levels is skipped. A record that does not exist, is a folder,
  is empty or is garbage is no work.
- **The deadline** is 5 s when none is given (`KIOKU_HOOK_DEADLINE` changes it) with a timeout of the hookup of 10 s, and
  it covers reading the input, reading the record and opening the house: an input or a record that does not end, and a
  base that another connection holds, are cut at the deadline with `{}` and status 0.
- **What it writes.** Nothing that any command does not write when it opens the house: no row, no file, no task, no
  memory. It only reads agents, drawers and folders, and it opens the database only when the record shows a commit or two
  files that could count.

## The warning of a full window

`user-prompt-submit` (`UserPromptSubmit`, when the person writes) and `post-tool-batch` (`PostToolBatch`, after a batch of
tools) tell the model, once for each session, that little room is left before the context compacts. They run no command
inside. There is no moment `post-compact`: `PostCompact` cannot say anything to anybody, and the rearming hangs from
`session-start-compact`. The input of each may be 32 MiB, because a batch carries what each tool returned and the prompt
carries what the person pasted; one byte more is a broken input. The hook takes 5 seconds and the hookup gives Claude Code
10 (the deadline is lower than the timeout because Claude Code throws away what a hook wrote when it cuts it). The hookup
has to register `UserPromptSubmit` and `PostToolBatch` with a `timeout` of 10 seconds, and has to give the terminal of the
agent `KIOKU_SESSION` equal to the `session_id` of the hooks; without it `kioku session agree` ends with 2.

- **When it warns**, in this order, and the first condition that fails gives `{}`: the input has no `agent_id` that is a
  text with something in it (a subagent has its own context and does not spend the warning of the session); there is a
  session (`session_id` and, if it is not good, `KIOKU_SESSION`); there is a house (`KIOKU_HOME` or the folders above the
  folder of the call, and it has a `.kioku` folder); `transcript_path` is a text that is an absolute path or begins with
  `~/` (resolved with `HOME`); what is used is known and there is a threshold; `used * 10 >= threshold * 9`, with whole
  numbers and checked operations (with a threshold of 400001, 360001 warns and 360000 does not); and the mark can be left.
  Failing to decide whether to warn is staying quiet.
- **The threshold** is the cut that Claude Code makes to compact by itself, repeated: the window of the model less 20000 for
  the answer and less 13000 of margin (967000 for a window of 1000000 and 167000 for one of 200000). The 20000 is the lower of
  the largest output of the model and 20000, and the hook does not know the largest output; the margin and the figure of
  167000 are read from the installed program and are not confirmed by the platform documentation. The window of a model is
  1000000, or 200000 when `CLAUDE_CODE_DISABLE_1M_CONTEXT` says yes. There is no threshold, and no warning, when
  `DISABLE_AUTO_COMPACT` or `DISABLE_COMPACT` says yes (`1`, `true`, `yes` or `on`, in any case, with blanks around) or when
  the first settings file that says anything about `autoCompactEnabled` with a boolean says `false`.
  - **The window that is asked for** is `CLAUDE_CODE_AUTO_COMPACT_WINDOW` and, when it cannot be read, the settings. The
    variable is read without blanks around; a last `k` or `m` in any case multiplies by a thousand or a million, the number
    in front may have decimals, and without a letter it is a whole number of tokens; empty, `abc`, `0` and negative numbers
    are ignored; what is lower than 100000 rises to 100000. In the settings, file by file in the order below: the
    `autoCompactWindow` of `modelSettings.<model>` (the model of the last real message of the record, compared letter by
    letter) when it is a whole number of 100000 or more, and the text `auto` there means the window of the model and ends the
    search; if it does not hold, the `autoCompactWindow` of the file with the same condition. A value that is not a whole
    number or is lower than 100000 is skipped and the next file is looked at: that last rule has no source in the platform
    documentation, which does not say what a setting below the least does. The window that holds is the lower of the one
    asked for and the one of the model.
  - **The window that a gateway declares**: `CLAUDE_CODE_MAX_CONTEXT_TOKENS`, with digits only (1 to 12 of them, and 1 or
    more), is the window of a model that Claude Code does not know. The hook does not know which names Claude Code knows and
    writes no list: every name with `claude` in it, in any case, is taken as known and the variable does not hold for it; for
    any other name it holds, and when the name has `[1m]` (in any case) only with `CLAUDE_CODE_DISABLE_1M_CONTEXT` set. With no
    model in the record it does not hold. This rule has no source in the platform documentation.
  - **The percent**: `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` with digits and, if at all, a point and more digits (`50`, `50.5`), no
    sign, no blanks, no exponent, more than 0 and at most 100, gives the lower of `floor((window - 20000) * percent / 100)`
    and the threshold above. It only lowers; `99` and `100` leave the usual one. What does not fit is ignored. It is counted
    with whole numbers.
  - **The last automatic cut**: a line of the record with `type` `system` and `subtype` `compact_boundary` has
    `compactMetadata` with `trigger` and `preTokens`. When the last cut with `trigger` equal to `auto` that the tail shows
    has a whole `preTokens` of 1 or more, the threshold is the lower of the one above and that number: it says at how many
    tokens this session compacts. A manual cut says nothing. **It does not cover the first cycle of a session**: if a session
    compacts at 200K and does not declare it, the warning does not come before the first compact. Only
    `CLAUDE_CODE_MAX_CONTEXT_TOKENS` helps there.
  - **The settings files**, from the one that binds most to the one that binds least, and the first one that gives a value that
    holds wins; a file that does not exist, cannot be read, is not JSON or is not an object is skipped: managed (the path in
    `KIOKU_MANAGED_SETTINGS` when it is set and not empty, and otherwise the managed file of the platform for the running
    operating system: `/etc/claude-code/managed-settings.json` on Linux,
    `/Library/Application Support/ClaudeCode/managed-settings.json` on macOS, or
    `C:\Program Files\ClaudeCode\managed-settings.json` on Windows), local (`<project>/.claude/settings.local.json`), project
    (`<project>/.claude/settings.json`) and user (`<user>/settings.json`). The project is `CLAUDE_PROJECT_DIR` when set and
    not empty and, when not, the folder of the call; the user is `CLAUDE_CONFIG_DIR` when set and not empty and, when not,
    the folder `.claude` of the user home variable of the process (`HOME` on Linux and macOS, `USERPROFILE` on Windows).
    `KIOKU_MANAGED_SETTINGS` exists so that tests do not read the managed file of the machine. The settings of the command
    line, the folder `managed-settings.d`, the macOS configuration profile (`com.anthropic.claudecode`), and the block `env`
    of the settings are not seen by the hook and are not read.
- **What is used** comes from the record of the conversation (`transcript_path`), read from its end in blocks of 256 KiB and
  up to 16 MiB from the end; a line that crosses blocks is read whole. A line that is not JSON, is not an object or nests more
  than 100 levels is skipped whole. What is used is the sum of `input_tokens`, `cache_creation_input_tokens`,
  `cache_read_input_tokens` and `output_tokens` of the `usage` of the last message of the assistant that counts
  (`message` of a line with `type` `assistant`). A field that is missing or `null` is 0; a field that is not a whole number
  of 0 or more that fits in 64 bits (a text, a boolean, a list, a negative, a decimal), or a sum that overflows, makes that
  message be skipped and the search goes back. The messages with `isSidechain` true (of a subagent), the ones of the model
  `<synthetic>` and the ones with no `usage` do not count. Going back, a compact cut found before a usage makes the base 0, and
  the search goes on only for an automatic cut that was not seen. What is used is **unknown**, and nothing is warned, when
  the file does not exist, cannot be read, is a folder or a pipe with nobody on the other side, or when no usage and no cut is
  within the 16 MiB.
- **What entered after** the last usage (or the cut) is not counted in it, and it is estimated, counting more rather than
  less: two letters (characters, not bytes) to a token, in the lines of the person (`user`, with their `message.content`) and in
  the attachments (`attachment`) of the kinds `hook_additional_context`, `hook_success`, `hook_blocking_error`,
  `queued_command`, `edited_text_file`, `total_tokens_reminder` and `silent_turn_reminder` with their fields `content`,
  `text`, `prompt`, `snippet` and `stdout`. Other lines, the `prompt_snapshot` that the platform keeps for itself and
  everything with `isSidechain` true do not count. A block (an object) of `type` `image` or `document` is worth 2000 whatever
  its size; an object with `content` or `text` counts those two fields; any other object counts all its values; a base64
  that is a text counts by its letters. When the estimate is more than 0, 2000 of slack are added. These figures are
  decisions to count more rather than less, not confirmed by the platform documentation.
  - **The prompt**: the input of `user-prompt-submit` carries `prompt`, the whole text that the person wrote, and the
    record does not have it yet; its letters are added (twice when the record has it already, which only brings the
    warning forward). A `prompt` that is not a text counts 0. `post-tool-batch` does not count it.
  - **The batch**: the input of `post-tool-batch` carries `tool_calls`, each with `tool_use_id` and `tool_response`. The
    platform writes the record late, so each answer is added once: the one whose `tool_use_id` (a text that is not empty) the
    record already holds in a result of the estimated lines is skipped; one with no id or an empty id is always added. What is
    not a list, an element that is not an object or an answer that is missing is skipped. `user-prompt-submit` does not read
    `tool_calls`.
- **The mark** is an empty file, `<house>/.kioku/session/<session>.warned`, next to the notes of the session. The folder is
  made when it is needed with permission 700 and the file with 600. The file is made with `O_CREAT | O_EXCL`, one atomic
  step: if it is there the session was warned, so eight calls at once in one session give one warning. It is left right
  before the answer is written, after the class of the agent is read and the answer is made; when writing the answer fails
  it is taken away, and once the deadline is over nobody leaves one. A folder in its place means that the session was warned.
  A mark that cannot be left (the folder of the sessions is a file, no permission) gives `{}`: without remembering, the
  warning would come in each batch. Below ninety percent, with no session, no house or no record that can be read, neither
  the mark nor the folder is made. No table or column is added and the database is not written; `kioku session close` and
  the rest of `kioku session` do not read or take away the mark, and it survives a close, so a resumed session does not warn
  again until a compact. **Marks pile up**: an empty file for each session that was warned, with no limit, and only a compact
  takes one away; nothing in the program walks that folder.
- **Rearming** is the function `rearm_window_warning(home, session)`, called by `session-start-compact` (see above): it takes
  away the mark of that session and of no other, and a mark that is not there is not a failure. It does not run in a
  subagent, because `SessionStart` does not run in one.
- **The answer** has only `hookSpecificOutput` with `hookEventName` (`UserPromptSubmit` or `PostToolBatch`) and
  `additionalContext`, no `systemMessage`, `continue` or `decision`. The text depends on who calls (`KIOKU_AGENT`, never the
  input): a worker of the house hears the second, and anyone else (an agent of any other class, nobody, an agent that does not
  exist, that is not UTF-8 or that is empty, and also when the database cannot be read) hears the first. The class is read
  only for this, with the usual way of opening the database, and a failure to read it is not a failure of the warning. The
  two texts are constants of the program.

```text
Little room is left before the context compacts. What is not written in the notes of this session is lost with the compact, and the owner of the house has to say it again: how you work together now, what is left to check (the owner's, a worker's or yours) and what is not verified yet. If the notes are up to date, nothing is lost. They are read with `kioku session show` and written with `kioku session agree <key> <text>` or `kioku session pending <key> <text>`.
```

```text
Little room is left before the context compacts. What is not written in the notes of this session is lost with the compact, and whoever gave you the job has to say it again: how you work together now, what is left to check (theirs, another worker's or yours) and what is not verified yet. If the notes are up to date, nothing is lost. They are read with `kioku session show` and written with `kioku session agree <key> <text>` or `kioku session pending <key> <text>`.
```

- **Failures.** With no house, no session, a folder that is not a house, a broken input, a record that cannot be read, a mark
  that cannot be left, a deadline that ran out or the hook itself failing (a panic), the answer is `{}`, one line, status 0
  and nothing on the errors: a hook that runs in each batch must not talk in each batch, and these moments can block
  (`UserPromptSubmit` can stop a message) when they fail badly. The only thing said to the person is that the warning could
  not be rearmed, in the message of `session-start-compact`. The deadline of 5 seconds covers opening the record, reading the
  input and reading the class of the agent; a record that does not open, an input that does not end or a database held by
  another writer are cut at the deadline with `{}` and without a mark, and the next call warns.
- **A hookup written by hand with a word too many does nothing until it is corrected.**
  `kioku hook claude-code post-tool-batch extra`, or with an option that does not exist, exits with 1 and a line
  `kioku: usage: ...` or `kioku: unknown option ...` on the errors. It is 1 and not 2 so that it does not block the
  message or the batch (see [Hooks](hooks.md)). The hookup of the program never writes one.
- **Measured on Linux.** With Claude Code 2.1.337 and the current hooks written by `kioku setup`, all seven moments
  (`session-start`, `session-start-compact`, `session-env`, `user-prompt-submit`, `post-tool-batch`, `stop`,
  `session-end`) fired with status 0: `session-start` delivered the opening, `session-start-compact` left the process
  pointer, `session-env` put `KIOKU_SESSION` in Bash, `env.KIOKU_AGENT` reached Bash (`kioku health` answered
  `kioku ok`), `user-prompt-submit` left `.watch`, and `session-end` archived a session note. In an earlier run with
  Claude Code 2.1.332 (older hook format), after a compact `SessionStart` ran and `From Kioku, after the compact` came
  back once with the notes and ladder, and `KIOKU_SESSION` was also seen in a subagent.
- **What is not measured here**: `session-start-compact` after a real `/compact` with the current hooks, a real `stop`
  bounce, that `env` of the settings reaches a subagent (and the context-window warning itself does not read the `env`
  block of settings files), that the record is written late as the documentation says, and what a quiet conversation
  leaves in a compact.

## The watch over what is not saved

The moment `user-prompt-submit` keeps watch over what the person says. When the person says something that sounds like a
correction, or when many messages of the person pass, and the agent wrote nothing in Kioku since then, the answer carries
one line that only the model reads. It stops nothing, opens no turn and says nothing to the person. **Whether something was
written is asked to the house, not to the record**: the record of the conversation is read only to count the messages of
the person. The watch speaks only when the person writes: `post-tool-batch` never carries its line. There is no moment,
command, option, dependency or migration for it: the table of moments, the limits of the input, the deadline and the
`timeout` are the ones of the warning of a full window.

- **Who is watched.** The main session (the input has no `agent_id` that is a text with something in it) of an agent that
  is registered and is not a worker: the same rule as `Who is bounced` in the moment `stop`, with the same code. Anyone
  else gets nothing from the watch. The session of the call (as for the notes of a session) is needed: with none, the
  watch says nothing.
- **The answer.** The one of the warning of a full window: `{}` or `hookSpecificOutput` with `hookEventName` and
  `additionalContext`, and no other field. When the warning and the line are due together, `additionalContext` is the
  warning, a line break and the line of the watch. They are independent: the watch neither spends nor looks at the mark of
  the warning, and a failure of one does not silence the other.
- **When the count began.** The first time the watch looks at a session it leaves a mark,
  `<house>/.kioku/session/<session>.watch`, a private file whose first line is that time, as the database writes a time
  (`YYYY-MM-DDTHH:MM:SS.mmmZ`, in UTC). From then on the mark says when the count of that session began; a mark that cannot
  be read or left is silence.
- **What a write is.** Anything that the agent of the call wrote in the house since the count began: an entry of the
  history of the house with its name (a memory saved or superseded, a jot, a task opened, taken, parked, noted, closed,
  reopened, edited or moved, a pin, a link and the rest), except the question that the opening asks by itself about a
  task that is quiet; a change of the map (a cable made or retired, an alias, a memory that starts to talk about a
  thing, which is also how a thing is made, and a thing merged or moved; a mention retired goes with its cable, and a
  mention that comes back after it was retired keeps its first time and does not count); and a note of the session of
  the call (the time its file was last written). The newest of them is the last write. Two sessions of the same agent
  share their writes: the house does not keep which session wrote.
- **What is a message of the person**, in the record of the conversation (`transcript_path`), read from its end with the
  reader and the limits of the warning: a `user` line that the moment `stop` takes for a line of the person (the same
  rule and the same code), or an `attachment` line whose attachment has `type` equal to `queued_command` (the way a
  message sent in the middle of a turn is kept), a `prompt` that is a text, `commandMode` absent or equal to `prompt`,
  and `origin` absent or with `kind` equal to `human` (the notices of tasks have `kind` equal to `task-notification` and
  do not count), and a line that does not say `isMeta` true. Nothing with `isSidechain` true counts. **The text is
  cleaned**: when it begins with `<pasted_content` that opening tag is taken away (up to its `>`) and, when it ends with
  a tag `</pasted_content...>`, that one too, and what is inside counts; any other text that begins with `<` is not the
  person talking (a local command, a notice of the system); a blank text does not count. **A `user` line with a list of
  blocks is judged block by block**: each block of type `text` is cleaned alone, a block that is not the person talking
  is dropped (not the whole message), and the message is what is left of the blocks of the person, joined with a blank.
  **A message counts only when a line of the agent that is not a subagent's is already behind it in the record**: the
  agent has had its chance to write. The `prompt` of the input of `user-prompt-submit` is never judged.
- **How far back it looks**, up to the first of: a compact (`compact_boundary`); a message of the person that is not
  newer than the last write, comparing the `timestamp` of its line with the time of the write as texts (a message whose
  line has no `timestamp` is taken as older, when there is a last write); a line of the watch itself (an attachment
  `hook_additional_context` of the event `UserPromptSubmit` or `PostToolBatch` whose `content`, a text or a list of
  texts, holds the fixed beginning of the line); or 40 messages counted. A line of the record of more than 2 MiB is
  skipped (it is not parsed and cannot be a message that counts), so that the look stays inside the deadline of the
  moment on a record with huge lines; a line of the agent in it (`"type":"assistant"`, with no `"isSidechain":true`),
  found by its bytes, is an answer of the agent. The look may use the first 60 percent of the deadline of the moment; if
  it is not over by then the watch says nothing, so that a long record never costs the moment its answer. The watch
  looks on its own thread while the warning of the window is decided: the hook waits for it until then and leaves it
  behind if it is still looking, even in the middle of a line. The same holds for the watch of Antigravity, which looks
  while the opening is gathered.
- **When it speaks.** With the messages counted from that point: a message is **suspect** when its first 1500 letters hold
  a phrase of the file of phrases (below). It speaks when there is at least one suspect, or when 15 or more messages are
  counted. **It rests**: when the look stopped at a line of the watch itself and fewer than 15 messages have been counted
  since then, it says nothing.
- **The line** has a fixed beginning that the look back finds, `Kioku watch:`. It says the fact: how many messages of the
  person, and the last write with what it was and its time (the name of the entry, with its number or its task when it has
  one, `wired` for a change of the map, `session note` for a note), or that nothing was written since the count began, with
  that time. It says facts and not orders: no `must`, no `required`, no `mandatory`, no sentence that begins with an
  imperative, no path, no proper name. The quotes are only there when there are suspects: up to 2, from the most recent
  suspect messages, the older first. **A quote is data that a person wrote**: at most 100 letters, beginning at most 30
  letters before the phrase that matched, with the blanks in a row made one, between double quotes, and escaped as the
  moment `stop` escapes the name of a file (control characters, the separators of line of Unicode and the characters from
  0x80 to 0x9f as `\u{<hex>}`, the quote and the backslash with a backslash). The count is `message` when it is one. The
  whole `additionalContext` fits in 10000 units of UTF-16.

```text
Kioku watch: <n> messages of the person since your last write in Kioku (<what>, <time>). These may hold a correction: "<quote>"; "<quote>". What a later session will need is saved with `kioku save`, or with `kioku session agree` when it is how you work together now.
```

```text
Kioku watch: <n> messages of the person and no write of yours in Kioku since this session began (<time>). What a later session will need is saved with `kioku save`, or with `kioku session agree` when it is how you work together now.
```

- **The file of phrases** is `<house>/.kioku/watch/corrections`: UTF-8 text, one phrase on each line. The owner writes it by
  hand and no command makes or changes it; it is read in each call. **The program carries no phrase of any language.** A
  blank line, or one that begins with `#` once the blanks at the sides are taken away, is not a phrase; the blanks at the
  sides go and the ones inside, in a row, are one. A message is compared in lowercase (the lowercase of Unicode, accents
  untouched) and with its blanks in a row made one, and the phrase has to fall in whole words: what is right before and
  right after the part that matches is not a letter or a digit (or is the edge of the text). There are no regular
  expressions. A mark of order of UTF-8 at the beginning of the file is taken away, and a line ends with `\n`, `\r\n` or
  `\r` and with no other character. The file and the message are compared as they are written, with no normalization of
  Unicode: the phrases are written with the accented letters in one piece, and a message with the accent as a separate
  character does not match. Limits: the file may be 64 KiB, a phrase 80 letters (measured once the blanks are taken away and made one)
  and the list 200 phrases (the 201st and the following are not read; blank lines, comments and phrases that are too long
  are not counted); a longer line is skipped; a file that is larger, does not exist, cannot be read, is not a file or is
  not UTF-8 is a house with no phrases. **With no phrases the watch goes on**: only the rule of 15 messages holds.
- **Failures and the deadline.** Every failure of the watch is silence: its part of the answer is not given, with no
  house, no agent (or one that is not registered, or a worker), no session, no record, a record that is broken, a mark
  that cannot be read or left, a database that does not answer, a deadline that ran out or the hook itself failing (a
  panic inside the watch does not silence the warning). It never changes the status or writes on the errors. It shares
  the deadline of the moment and **writes only its mark**: no database row, no other file.
- **What is not measured here.** A line of the record as Claude Code leaves it in a real session, with
  `queued_command` and `<pasted_content>` as the platform leaves them; the cost of reading the record in a very long
  session; the cost of asking the house in a house with millions of entries; which words of which language a house
  puts in its file (the program has none); and any live conversation on a real Mac (on macOS the tests run on GitHub
  macOS runners, the hooks are the same as on Linux, and no live conversation has been seen on a Mac yet).
