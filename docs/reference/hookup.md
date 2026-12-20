# Hookup

What `kioku admin hookup` shows for each platform, block by block.

`kioku admin hookup <platform> --agent <name>` shows what to put in the settings of a platform so that it starts the hooks
and the program for assistants (`kioku-mcp`) as that agent. **It writes no file.** It does not open or write a file of
settings or a folder of a platform (the folders of Claude Code, Antigravity, OpenCode and Codex, in the folder of the user or
in a project): a person, or a later step with permission, writes what it shows. The only thing it writes is what every
command writes when it opens the house. `<platform>` is one of the names that `kioku hook` has (`claude-code`,
`antigravity`, `opencode`, `codex`). `--agent` is required, is written `--agent <name>` or `--agent=<name>`, and only this command
takes it. Only the owner of the house runs it, as for every `admin` command.

The agent has to be registered, and **it cannot be the owner of the house**: a setting cannot give the orders of the owner
to a model. A `worker` is valid, because it has fewer permissions and not more. The refusal of the owner says
`kioku: agent '<name>' is the owner of the house; a platform has to start an agent that is not the owner` and, in a
`hint: ` line, that `kioku admin agent add` registers one. A name that is not registered says
`kioku: agent '<name>' is not registered; ask the owner to add it`.

The checks run in this order and the first refusal is the answer; none of them leaves anything written. The shape of the
command (2); the house and who calls (3 or 1); the platform (1); the agent is registered (1); the agent is not the owner
(1); the program can be trusted (1); the paths fit in a line of settings (1). Exit statuses: 0 shown, 1 refused with its
cause, 2 the command is badly written, 3 the house does not answer.

## The form of the output

On the standard output, and only there, in ASCII with no control byte:

```text
hookup <platform> | agent <name> | <n> blocks
executable <path of the kioku program>
block <name> | <where it goes>
<the body of the block, one or more lines>
end block
note: <one line of text>
```

The first line says the platform, the agent and how many blocks come out. The second says the executable. Each block starts
with `block <name> | <where it goes>` and ends with a line that is exactly `end block`; the body never has a line equal to
that. Outside the blocks every line starts with `hookup `, `executable `, `block `, `end block` or `note: `. The blocks
come in this order: `claude-code` has `settings` and `mcp`, `antigravity` has `hooks` and `mcp`, `opencode` has
`plugin` and `mcp`, and `codex` has `hooks` and `mcp`. `settings`, `hooks` and `mcp` are valid JSON (the one of `opencode` too, though its file is called
`.jsonc`; the `mcp` block of `codex` is TOML) and `plugin` is JavaScript, an ES module. The text of "where it goes" is documentation (which file and for
which reach): **the program does not read or check those paths, and it does not check that the files of the platform are
where the text says.** When `kioku-mcp` is not in the same folder as `kioku` there is no block `mcp` and a line `note: `
names `kioku-mcp`:

```text
note: kioku-mcp is not in the same folder as kioku, so there is no mcp block; put the program for assistants next to kioku and run this again
```

**What is shown is added, not pasted over what the person has.** Pasted whole, a block would replace the hooks or the
servers that the person already has. Each platform says it in a line with the words `add` and `do not replace`, and
`claude-code` and `antigravity` say with the words `first version` what to take out: the hooks of the first version of
Kioku (the ones that start `kioku.sh`), when they are still in that file, are taken out first, or the opening arrives
twice.

## The program that is shown

The executable is the one that is running (`current_exe`), resolved: no link, no `.` and no `..`, absolute. It is not
searched in `PATH` or in any variable: what is shown is what will be started. `kioku-mcp` is the one in the same folder,
with that name, resolved the same way. The house that the setting writes is the one that the other commands find (from
`KIOKU_HOME`, from the folders above the folder where it runs or, last, from the home folder of the user), absolute and
resolved: never the working folder or the
text of the variable as it was written. Every hook says who calls and the house in the words of `kioku hook`, which end
in `--agent <name> --home <house>`: as the words of the program in `claude-code` and in the plugin of `opencode`, and in a
line with the program and the house in double quotes in `antigravity` and `codex`. No variable goes in front of a hook, and every
block `mcp` has `KIOKU_AGENT` and `KIOKU_HOME` in its environment (`env` in `claude-code`, `antigravity` and `codex`,
`environment` in `opencode`). **The house is written only when it is not the folder of the user** (`HOME`, or `USERPROFILE`
on Windows): when it is, the program finds it there by itself, and the setting has no `--home` and no `KIOKU_HOME`. The
setting sets no other variable, and none that says what kind of agent calls.

**What can be trusted.** Before it says anything the hookup checks that the executable, `kioku-mcp` when there is one, and
every folder of the path up to `/` can be trusted. A file or a folder can be trusted when it belongs to the user that runs
the program or to root, and nobody else can write it: the write bit of the group and the one of everybody else are off
(`0o022`). The one exception is a folder of root with the sticky bit, as the folder for temporary files is; a folder with
the sticky bit that belongs to the user does not count. The user that runs the program is the owner of `/proc/self`; on
a system without `/proc` (macOS), the program creates a new temporary file in the system temporary folder and reads its
owner. Only when neither can be read is the hookup refused with a sentence that says so; it does not guess. What cannot
be looked at cannot be trusted. The refusal is status 1, nothing on the standard output, and on the errors
`kioku: the executable cannot be hooked up: <path> is writable by other users` (or `is not owned by you or root`) and
`hint: ` lines that say to take the write permission of the group and of others away with `chmod`, or to install the program
in another folder. The path is written escaped, as the reader of commands escapes what a person wrote. **It is checked when
the setting is shown and not each time the platform starts the hook**: the setting starts the executable directly, with no
script that checks again, so a file that is changed after the hookup is not looked at again; checking at each launch is a
layer that the house can add.

**What can be trusted on Windows.** Stable Rust does not read the owner or the permissions of a file on Windows, so they
are not checked. The executable and `kioku-mcp` have to be under the folder of the user (`USERPROFILE`) or under the folder
of the programs (`ProgramFiles`), which Windows keeps from other users. Otherwise the refusal is status 1 and
`kioku: the executable cannot be hooked up: <path> is neither under the folder of the user (USERPROFILE) nor under Program
Files`, with a `hint: ` line that says to install the program in one of them. When the program is shown, the last line is
`note: on Windows the owner and the permissions of the program and of its folders are not checked: it is trusted because it
is under the folder of the user (USERPROFILE) or under Program Files`. `kioku admin install` says the same note, and it does
not check the owner of the folders it writes in.

**The characters that fit in a setting.** The path of the executable, the one of `kioku-mcp` and the one of the house are
written as they are inside a text of JSON, a program and its words or a file of JavaScript, and there any path that is
UTF-8 text fits, a space included. A path that is not UTF-8 text is refused with status 1, nothing on the standard output
and `kioku: <what> cannot be written in a setting: it is not UTF-8 text` as the first line of the errors, with `<what>` one
of `the executable path`, `the kioku-mcp path` and `the house path`, followed by a `hint: ` line that says to move the
program or the house.

**The characters that fit in a line.** A line that a shell reads (the hooks of `antigravity`) writes the path of the
executable and the one of the house between double quotes. Inside them `sh` reads `"`, `$`, a backtick and `\`, and
`cmd.exe` reads `"` and `%`, so a path with one of those or with a control character is refused: the status is 1, there is
nothing on the standard output and the first line of the errors is `kioku: <what> cannot be written in a settings line: it
has a character that a shell reads inside double quotes: " $ ` \ % or a control character`, with `<what>`
`the executable path` or `the house path`, followed by a `hint: ` line that says to move the program or the house to a path
without those characters. Both checks come after the trust and before anything is written. The name of the agent has no
sentence of its own: only names of 1 to 64 lowercase letters, digits, `-` and `_` can be registered, so another byte is an
agent that is not registered.

On Windows a path fits only when it is on a disk with a letter: the long form `\\?\` is taken away and every `\` is written
`/` (`C:\kioku\bin\kioku.exe` is written `C:/kioku/bin/kioku.exe`, which Windows reads as the same path). A
path of a server (`\\server\share`) does not fit, and the reason in the refusal is `it is not UTF-8 text on a disk with a
letter`.

A letter outside ASCII in a path is shown as an escape of JSON (`\u` and four hex digits) inside the blocks and the
plugin, which JSON and JavaScript read as the same letter, so that the output stays in ASCII; the line `executable` writes
it escaped as the reader of commands does.

## `claude-code`

Block `settings`, which goes in `~/.claude/settings.json` for every project, `.claude/settings.json` for one project or
`.claude/settings.local.json` for you alone in one project. It is an object with only the key `hooks`. Each event is a
list of groups with `hooks` and, when the moment has one, `matcher`; each hook is `{"type": "command", "command":
"<executable>", "args": ["hook", "claude-code", "<moment>", "--agent", "<name>", "--home", "<house>"], "timeout":
<seconds>}`, without `--home` and its house when the house is the folder of the user. With `args`, Claude Code starts the
program with those words and no shell: no variable goes before it, no quote is needed for a path with a space, and on Windows
the program is the `.exe` itself. The `timeout` of each hook is the one of the row of its moment in the table of `kioku hook` (the
column "Timeout of the hookup" of Hooks) and is higher than its deadline, because Claude Code throws away what a hook
wrote when it cuts it. The settings have no `onFailure`, `async`, `asyncRewake` or `shell`: a hook that fails does not
stop an action.

| Event | `matcher` | Moment (`kioku hook claude-code ...`) | `timeout` |
|---|---|---|---|
| `SessionStart` | `startup\|clear` | `session-start` | 30 |
| `SessionStart` | none, the key is absent | `session-start-compact` | 30 |
| `SessionStart` | none, the key is absent | `session-env` | 5 |
| `SessionEnd` | none | `session-end` | 5 |
| `Stop` | none | `stop` | 10 |
| `UserPromptSubmit` | none | `user-prompt-submit` | 10 |
| `PostToolBatch` | none | `post-tool-batch` | 10 |

`SessionStart` has its three groups in that order. `session-start` goes with `startup|clear` because a new session and a
`/clear` start with no context (in `resume` and `fork` the model already has the conversation) and its hook does not look at
`source`, so the matcher is the only thing that ties it. `session-start-compact` has no matcher: it runs on every start to
leave the pointer from the process of Claude Code to the session (see Sessions), and it looks at `source` to give back
only after a compact. There is no `PostCompact`: it delivers nothing to the model.

**When the program is not there.** No hook has a fallback: there is no shell to run one. When the house does not answer,
`kioku hook claude-code session-start` gives the model this constant:

```text
Kioku does not answer: this session runs without memory, and the owner of the house does not know yet. Whether something is in Kioku cannot be known today.
```

When the program is missing or cannot start, nothing answers: Claude Code takes the hook as failed, which does not stop
the session or an action (the settings have no `onFailure`), and the model gets no opening. Before the program is taken
away, its hooks are taken out of the settings (`kioku admin uninstall`).

**The session in the terminal.** Claude Code sets `CLAUDE_CODE_SESSION_ID` automatically in Bash and PowerShell tool
subprocesses, hook subprocesses and stdio MCP servers (which Kioku reads directly). On Unix, `kioku hook claude-code
session-env` (the third group of `SessionStart`, with no matcher so it runs on `startup`, `resume`, `clear`, `compact`
and `fork`) also reads `session_id` from the hook input and appends one line `export KIOKU_SESSION=<id>` to the file
named by `CLAUDE_ENV_FILE`, only when the id is a valid session name (1 to 128 ASCII letters, digits, `-` and `_`). On
Windows, `CLAUDE_ENV_FILE` is not available in PowerShell hooks, so `session-env` writes nothing and Kioku relies on
`CLAUDE_CODE_SESSION_ID`. Without `CLAUDE_ENV_FILE`, without `session_id` or with an id that is not valid, it writes
nothing. It needs no house and no agent, and it answers `{}` with status 0 whatever happens.

**`SessionEnd` is in the settings and not in a plugin.** Claude Code gives 1.5 s to all the hooks of `SessionEnd` and raises
that budget only with the `timeout` of a settings file; the one of a plugin does not raise it. The output says so:

```text
note: the timeout of SessionEnd is 5 s and goes in settings.json and not in a plugin: Claude Code gives 1.5 s to all the hooks of SessionEnd and raises that only with the timeout of a settings file
```

The notes of `claude-code` that say what to add and what to take out:

```text
note: add these groups to the hooks that settings.json already has; do not replace the file
note: if the hooks of the first version of Kioku (the ones that start kioku.sh) are still in that file, take them out first or the opening arrives twice
```

Block `mcp`, which goes in `.mcp.json` in the root of the project (Claude Code asks the person to approve it the first time
the project is opened): `{"mcpServers": {"kioku": {"command": "<kioku-mcp>", "args": [], "env": {...}}}}`. **`claude mcp add`
does not take a JSON**: it takes the name, one `--env` for each of the two variables and, after `--`, the program, all
written by hand. (`claude mcp add-json` takes the JSON of one server, the object under `kioku`, and not the whole block.)
The block shows what to put, not a command. Measured with Claude Code 2.1.337 on Linux: `claude mcp add-json` registers
the server and `claude mcp remove` takes it out. In an earlier run with Claude Code 2.1.332, the block `mcp` saved as
`.mcp.json` in the root of the project was read and connected the server; a session without a screen asks no approval,
so the question of approval was not seen.

## `antigravity`

Block `hooks`, which goes in `~/.gemini/config/hooks.json` for every workspace or `.agents/hooks.json` in one workspace.
It is an object with the single key `kioku`, the name of the group, with the events `SessionStart`, `PreInvocation`,
`PreToolUse` and `Stop` and no other: `PostToolUse` and `PostInvocation` are not tied. `SessionStart`, `PreInvocation` and
`Stop` are a list of hooks; `PreToolUse` is a list with one group `{"matcher": "run_command", "hooks": [...]}`. The events
come from the table of moments of the platform, one entry for each moment. There is no `enabled`.
Each command is one line, `"<executable>" hook antigravity <moment> --agent <name> --home "<house>"` on Linux and macOS
(and prefixed with `call ` on Windows: `call "<executable>" hook antigravity ...`), without
`--home` and its house when the house is the folder of the user. Antigravity runs it with `sh` on Linux and macOS, and
with `cmd.exe /c` on Windows. Because `cmd.exe /c` strips the first and last double quote when a command line holds two
or more quoted arguments, the leading `call ` keeps both the executable and `--home` paths intact; double quotes work in
both shells so a space, a `'` or a letter outside ASCII fits, and what a shell reads inside double quotes does not (see
The characters that fit in a line). Nothing else goes in front of the program and nothing after the words.

| Event | Moment (`kioku hook antigravity ...`) | `timeout` |
|---|---|---|
| `SessionStart` | `session-start` | 30 |
| `PreInvocation` | `pre-invocation` | 10 |
| `PreToolUse`, matcher `run_command` | `pre-tool-use` | 10 |
| `Stop` | `stop` | 10 |

**When the program is not there.** No line has a fallback. The program answers by itself within its deadline, which is
lower than the `timeout`, whatever the house does, `pre-tool-use` allows a command when it cannot judge it, and `stop`
answers `{}`, which lets the turn close, when it has nothing to say or fails. When the
program is missing or cannot start, the shell ends with a status that is not 0 and says nothing on the standard output.
The documentation of Antigravity says that the failure of a hook of the user is logged and ignored, and the agent goes
on; this is not measured with `agy`. Before the program is taken away, its hooks are taken out of the settings
(`kioku admin uninstall`). The veto of `pre-tool-use` is a help and not a barrier. The session of the terminal in
Antigravity is already given by `pre-tool-use`: it rewrites the command of the session with
`export KIOKU_SESSION=<conversationId>`, and any other command that holds an order of Kioku with a line that sets
`KIOKU_SESSION` only when the shell has none; who calls and the house go the same way (see Who calls in the terminal of
the agent), so the hookup sets nothing more. Block `mcp`: the same form as `claude-code`, in
`~/.gemini/config/mcp_config.json` for every workspace or `.agents/mcp_config.json` in one workspace.

```text
note: add the kioku group to the hooks.json that already exists; do not replace the file
note: if the hooks of the first version of Kioku (the ones that start kioku.sh) are still in that file, take them out first or the opening arrives twice
note: measured with agy 1.5.20: an empty object {} in pre-tool-use denies the command, and in pre-invocation it changes nothing
note: measured with agy: allow leaves the decision to the permission policy, and a policy that asks still asks
note: measured with agy 1.5.20: a hook that the platform kills at its timeout blocks the command; the hook of Kioku ends by itself before that and allows
note: measured with agy 1.5.20: a deny of another hook wins over the allow of Kioku
```

## `opencode`

Block `plugin`, which goes in `kioku/index.js`: a folder named `kioku` with this file inside, in `.opencode/plugins/` of a
project or in `~/.config/opencode/plugins/` for every project. It is an ES module with a default export
`{ id: "kioku", async setup(ctx) { ... } }`, no package and only `node:child_process`. The executable, the agent, the house,
one wait in milliseconds for each moment and the constant of the failure are literals at the top of the file, and the other
lines are the same for every house. Each run is `<executable> hook opencode <moment> --agent <name> --home <house>`
(without `--home` and its house when the house is the folder of the user, which the file then has as `null`), started
without a shell, with the folder of the plugin (`ctx.location.directory`) as its working folder, the environment of the
process as it is, and a JSON object with `cwd` (that folder) and `sessionID` on its input. The output is read as UTF-8 text
without cutting a letter between two pieces, and its field `additionalContext` is the text. Each wait is the `timeout` of
the row of its moment (30000 ms for `session-start` and `session-compact`, 5000 ms for `session-end` and `reminder`),
written once in the file (OpenCode sets none); when it runs out the process is killed with `SIGKILL`, so a program that
ignores `TERM` does not stay alive. The `systemMessage` that the output may carry is not used. The plugin registers four
hooks:

- `ctx.session.hook("context", ...)` pushes in each call to the model of each session one text in `event.system`, the
  opening, and after it the text of a compact and the reminder when there are. The opening of a session is asked for
  once: the promise is kept before it is waited for, so the calls that arrive at the same time share it, and a failure is
  kept like any other text and is not tried again. Whatever fails (the program is missing or does not start, does not
  answer in time, does not say a JSON object with a text in `additionalContext`, or the plugin itself breaks) the opening
  is the constant of the program that is copied above, and the hook never throws, so no failure stops the call to the
  model. After a compact, the first call asks `session-compact` once and its text goes after the opening in that call and
  in every later call of the session, until the next compact; a failure adds no text. When work was counted, the call
  asks `reminder` with `writes`, `commits` and `since` (only when the count changed since it last asked), adds its text
  once, and the count starts again.
- `ctx.tool.hook("execute.after", ...)` counts, for each `sessionID`, the files written (the tools `write`, `edit`,
  `patch` and `apply_patch`) and the commits made (`git commit` in the tool `shell` or `bash`), and clears the count when
  the agent calls a tool of the server `kioku` or runs `kioku` in the terminal. A call that ended with an error does not
  count.
- `ctx.event.subscribe({ types: ["session.compaction.ended", "session.deleted"] })` reads the end of a compact, which
  marks it (a `session.compacted` that arrives marks it too), and `session.deleted`, which runs `session-end` without
  waiting for it and forgets the session. OpenCode 2.4.6 logs a warning for a type it does not have, so `session.compacted`
  is not asked for.
- `ctx.shell.hook("create.before", ...)` sets `KIOKU_AGENT` and `KIOKU_HOME` (the agent and the house that the file has as
  literals; the house only when it is not `null`), and `KIOKU_SESSION` when the event has a `sessionID` that is a session
  name, in `event.env` for each variable that `event.env` does not have yet, and never throws (see Who calls in the
  terminal of the agent).

The registration of the hooks of the tools, of the events and of the shell is each inside its own `try`, so a version of
OpenCode that does not have one of them still gets the opening.

Block `mcp`, which goes in `opencode.jsonc` in the root of the project or in `~/.config/opencode/opencode.jsonc` for every
project: `{"mcp": {"servers": {"kioku": {"type": "local", "command": ["<kioku-mcp>"], "environment": {...}}}}}`. It has no
`enabled`.

**OpenCode 1.x and 2.x.** The V2 plugin (`plugins/kioku/index.js`) and `mcp.servers.kioku` above are for OpenCode 2.x.
OpenCode 1.x reads local MCP servers under `mcp.<name>` and loads direct `.js` files from `~/.config/opencode/plugins/`
that export a named plugin function. The V1 plugin returns the same moments in the hooks of 1.x:
`"experimental.chat.system.transform"` (pushing the opening, the text of a compact and the reminder into
`output.system`), `"experimental.session.compacting"` (which marks a compact), `"tool.execute.after"` (which counts the
work as above, with the command in `args.command`), `"event"` (`session.compacted` marks a compact and `session.deleted`
runs `session-end`) and `"shell.env"` (setting `KIOKU_AGENT`, `KIOKU_HOME` and, when the input has a `sessionID` that is a
session name, `KIOKU_SESSION` in `output.env`), each with its own `try`. Before writing OpenCode settings, `kioku setup`
and `kioku admin install` (when `opencode` is found) run `opencode --version`: for 1.1.50 and newer in 1.x they write
`mcp.kioku`, the rules file and (on Linux and macOS for `setup`, always for `admin install`) the V1 plugin at
`plugins/kioku.js` (level 2, works on its own); for 1.x below 1.1.50 (which lacks `shell.env` in the binary) they write
`mcp.kioku` and the rules file without a plugin (level 1, works when asked); for 2.x they write `mcp.servers.kioku`, the
rules file and the V2 plugin at `plugins/kioku/index.js`; when the version cannot be read or is outside 1.x and 2.x,
`kioku setup` leaves OpenCode untouched, reports `not connected`, connects the other tools and exits with 1, while
`kioku admin install` refuses before writing anything. `kioku admin hookup opencode` keeps the 2.x form.

```text
note: add the mcp block to the key mcp of opencode.jsonc and keep the plugin in its own folder kioku; do not replace the file
note: measured with OpenCode 2.4.2: the plugin loads as the folder kioku with index.js, as the single file kioku.js and from the global folder, without Plugin.define
note: measured with OpenCode 2.4.2: one instance of the plugin runs for each project, and each session receives the drawer of its project
note: KIOKU_SESSION is set in the terminal of OpenCode only when the hook of its terminal gives the session; this is not measured with OpenCode
note: not measured with OpenCode: session-compact after a compact, session-end when a session is deleted, and the reminder of work written without Kioku
```

## `codex`

Block `hooks`, which goes in `~/.codex/hooks.json` (`$CODEX_HOME/hooks.json`) for every project or `.codex/hooks.json` in
one trusted project. It is an object with the single key `hooks`, with the events `SessionStart`, `UserPromptSubmit` and
`Stop` and no other. Each event is a list of groups `{"matcher": ..., "hooks": [...]}`; only the group of
`session-start` has a matcher, `startup|clear`, and the group of `session-start-compact` follows it under `SessionStart`
with none. Each hook is `{"type": "command", "command": "<line>", "timeout": <seconds>}`, and the line is
`"<executable>" hook codex <moment> --agent <name> --home "<house>"` on Linux and macOS (after `call ` on Windows),
without `--home` and its house when the house is the folder of the user. Codex runs the line with a shell, so the program
and the house go in double quotes, as for `antigravity` (see The characters that fit in a line). Nothing else goes in
front of the program and nothing after the words.

| Event | Moment (`kioku hook codex ...`) | `timeout` |
|---|---|---|
| `SessionStart`, matcher `startup\|clear` | `session-start` | 30 |
| `SessionStart` | `session-start-compact` | 30 |
| `UserPromptSubmit` | `user-prompt-submit` | 10 |
| `Stop` | `stop` | 10 |

Block `mcp`, which goes at the end of `~/.codex/config.toml` (`$CODEX_HOME/config.toml`). It is TOML and not JSON: the
table `[mcp_servers.kioku]` with `command` and `args`, and `[mcp_servers.kioku.env]` with `KIOKU_AGENT` and, when it is
written, `KIOKU_HOME`, between the lines `# kioku-managed begin` and `# kioku-managed end`, the same block that the
installer writes. Codex runs a new or changed hook only once the person trusts it: after the hooks are written, the
person opens Codex and approves them with `/hooks`. What the four moments do is in The platform `codex`.

```text
note: add these groups to the hooks that hooks.json already has; do not replace the file
note: Codex runs a new or changed hook only once it is trusted: open Codex and approve the hooks of Kioku with /hooks
note: set memories = false under [features] of config.toml, so that Codex keeps no memory of its own
note: measured with codex-cli 0.179.0: SessionStart and UserPromptSubmit take hookSpecificOutput.additionalContext
note: Stop answers with decision block and a reason, which Codex reads as the next prompt, as its documentation says; this is not measured with Codex
```

## The program for assistants in the three platforms

The block `mcp` of each platform starts `kioku-mcp` by its whole path with `KIOKU_AGENT` and `KIOKU_HOME` in its environment,
and the server is named `kioku`. A server started with only what the block says runs a command (`list`) as the agent of the
setting. Claude Code sets `CLAUDE_CODE_SESSION_ID` in the environment of stdio MCP servers (the process pointer follows
`/clear`), and OpenCode sends the active session id in each call under `params._meta["ai.opencode/sessionID"]`; `kioku-mcp`
reads that metadata key when the tool call gives no explicit `session` argument and the value is a valid session name
(invalid values are ignored and the server falls back to its own `mcp-...` session). Antigravity does not document passing
`conversationId` to MCP servers. Measured with OpenCode 2.4.2: it runs
the calls to the server inside a block of code of its own, and when one call comes back marked as an error it cuts the
block, so a model that asked for two calls together sees only the one that failed. That is the conduct of OpenCode and not
of the server.

## What the setting says, from the table

There is no second list of moments, deadlines and `timeout` written by hand: the `timeout` of each hook comes from the row
of its moment in the table of its platform, and so does the event. A test of the repository goes through the table of each
platform and checks that every moment appears exactly once in the setting of its platform with its `timeout` and with a
deadline lower than it (with `opencode`, in the plugin: its wait is the `timeout` of its row), and that no moment appears
that is not in the table. Another passes every command of a hook that the hookup shows through the reader of commands, with
the input closed or empty and a house to use and throw, and it has to exit with 0.

**What a hand-written exit 2 does.** This is why the setting is shown and not asked to be written by hand: a hook of Claude
Code that exits with 2 does not mean the same in each moment (according to its documentation, read on 29 November). In
`user-prompt-submit` it rejects the message of the person. In `post-tool-batch` it cuts the batch before the next call to
the model. In `stop` it does not let the agent stop: it goes on working with the text of the error as a new instruction,
and while the hook stays badly written it happens again at each close of a turn. The same holds for the warning of a full
window, which rests on `user-prompt-submit` and `post-tool-batch`. A moment written wrong in a setting exits with 1,
not 2, for this reason (see Hooks).

## What is measured, and what is not

The output says it and this section says it again, with the same text. What was run with the real platform says the
platform and its version; what is said as not measured was not run.

- `claude-code`, measured on Linux with Claude Code 2.1.337 using the current shell-free hooks written by `kioku setup`:
  all seven moments (`session-start`, `session-start-compact`, `session-env`, `user-prompt-submit`, `post-tool-batch`,
  `stop`, `session-end`) fired with status 0; `session-start` delivered the opening to the model; `session-start-compact`
  left the process pointer; `session-env` wrote `KIOKU_SESSION` via `CLAUDE_ENV_FILE`; `env.KIOKU_AGENT` reached the Bash
  tool (`kioku health` answered `kioku ok`); `user-prompt-submit` left `.watch`; `session-end` archived a session note;
  and the model saved and retrieved memories without being asked. In an earlier run with Claude Code 2.1.332 (older hook
  format), `systemMessage` in `SessionStart` was seen on screen, `KIOKU_SESSION` was seen in a subagent, the ladder and
  session notes came back once after a compact, and `.mcp.json` connected the server. Not measured with the current
  hooks: `session-start-compact` after a real `/compact`, a real `stop` bounce after writing work without moving the
  ladder, `env` inside a subagent, the approval question of `.mcp.json` on a screen, and a slow `SessionEnd` hook
  exceeding 1.5 s.
- `opencode`, measured on Linux with OpenCode 2.4.4 (`opencode run --standalone`) using the current plugin and
  `opencode.json` written by `kioku setup`: `ctx.session.hook("context")` ran `session-start` with `--agent` and
  `HOME_DIR = null` and delivered the opening to the model; `ctx.shell.hook("create.before")` passed `KIOKU_AGENT` to the
  shell (`kioku health` answered `kioku ok`); the MCP server connected; and the model saved and retrieved memories without
  being asked. In earlier runs with OpenCode 2.4.2 (older plugin format), the plugin also loaded as `kioku/index.js`,
  `kioku.js` and from the global folder without `Plugin.define`, ran one instance per project, and OpenCode cut a
  multi-call block when one server call returned an error. Also measured with OpenCode 2.4.4: `opencode plugin list`
  lists `kioku`, and `opencode mcp list` against the running service connects `kioku` once the service finishes booting
  MCP servers for the directory (the very first `opencode mcp list` in a fresh directory, or
  `opencode mcp list --standalone`, can answer `No MCP servers configured` before startup finishes). Measured with
  OpenCode 1.19.6 and 1.1.4: `opencode-ai` 1.1.4 rejects `mcp.servers` as invalid configuration, while `mcp.kioku`
  connects `kioku` in `opencode mcp list` on both 1.1.4 and 1.19.6; the V1 plugin at `plugins/kioku.js` loads cleanly
  in both 1.1.4 and 1.19.6, and in four `opencode run --model opencode/big-pickle` sessions on 1.19.6 delivered the
  opening without tool calls, passed `KIOKU_AGENT` to `bash` (`kioku health` answered `kioku ok`), saved a decision
  without being asked and recalled it in a new session. Checked in the published `@opencode-ai/plugin` types and
  `opencode-linux-x64` binaries: 1.1.50 is the first 1.x release with both hooks
  (`experimental.chat.system.transform` and `shell.env`), while 1.1.49 and 1.1.4 have no `shell.env`, so Kioku writes
  the V1 plugin and reports level 2 only from 1.1.50 onward (below 1.1.50 it writes `mcp.kioku` and rules only, level
  1). Not measured: a session with a screen (TUI), a session through the shared service (without `--standalone`) on
  2.x, live model sessions on 1.1.50 or 1.1.4 (free-tier HTTP 429; the 1.1.4 log confirmed `plugins/kioku.js` loaded
  and `experimental.chat.system.transform` injected the opening, while `shell.env` is absent from the binary),
  coexistence with another plugin, and `KIOKU_SESSION` in its terminal (OpenCode's shell hook does not receive the
  session).
- `antigravity`, measured on Linux with `agy 1.6.1` using the current shell-free hooks written by `kioku setup` (and no
  `|| printf` fallback): `session-start` and `pre-invocation` ran and delivered the opening to the model without tool
  calls; `pre-tool-use` rewrote `run_command` so `KIOKU_AGENT` reached the terminal (`kioku health` answered `kioku ok`,
  while `KIOKU_SESSION` stayed unset in the terminal); the model saved a decision via MCP and retrieved it in a new
  session without being asked; and with the `kioku` binary missing or exiting with status 1 and no output, `agy` still
  let the terminal command run.
  Earlier runs with `agy` 1.5.20 used the older hook format (with a `printf` fallback) and saw that `{}` in `pre-tool-use`
  denies the command, `{}` in `pre-invocation` changes nothing, a hook killed at `timeout` blocks the command while Kioku
  ends before it and allows, `allow` leaves the decision to the permission policy, and a `deny` of another hook wins over
  the `allow` of Kioku. Not measured with `agy 1.6.1`: `{}` with status 0 or a `timeout` kill with the current hook
  format, how two hooks of `pre-tool-use` are joined beyond a `deny` against an `allow`, `metadata.user_markdown`, how
  much text an injected step may carry, and Windows or macOS.

- `macOS`: the workspace tests, universal package checks (`install.sh`, `kioku setup`, `kioku-mcp`) and real-tool setup
  checks (Claude Code and OpenCode without accounts) run on GitHub macOS runners, and the hooks are the same as on
  Linux. No live conversation has been observed on a Mac yet (including process-pointer parent PID matching with real
  `claude` / `agy` and MCP `_meta["ai.opencode/sessionID"]` with real OpenCode on macOS).
- `Windows`: measured on Windows 11 (x86_64): `install.ps1` and `kioku setup` in PowerShell 5.1 (`ExecutionPolicy =
  Restricted`), PowerShell 7 and a non-admin standard local user account; OpenCode 2.6.4 live conversation with the
  plugin at `%USERPROFILE%\.config\opencode\plugins\kioku\index.js`, rules file and `kioku-mcp.exe` (and `child.kill()`
  timeout cleanup on Windows Node 26.15.1); Claude Code 2.1.353 `claude mcp add-json` / `claude mcp get kioku`
  (`Connected`), `SessionStart` (`session-start` delivering `additionalContext`, `session-start-compact`, `session-env`),
  `UserPromptSubmit` and `SessionEnd` hooks observed firing via `uv_spawn` with status 0 without an account (leaving
  `.kioku/session/*.watch`), clean `ENOENT` continuation without hanging when `kioku.exe` is missing, and
  `CLAUDE_CODE_SESSION_ID` in both `kioku.exe` and `kioku-mcp.exe`; and Antigravity 1.6.1 detection at
  `%LOCALAPPDATA%\agy\bin\agy.exe` with `hooks.json` (`call "..."`) commands run directly through `cmd.exe /c`. Not
  measured on Windows: a live model conversation in Claude Code, the Claude Code hooks that require a model turn
  (`PostToolBatch`, `Stop`, `SessionStart` on `compact`), hook firing or a live conversation in Antigravity (`agy.exe`
  stops at Google OAuth login before firing hooks), which shell Antigravity's `run_command` uses on Windows, OpenCode
  1.x, and Windows ARM64.

## Who calls in the terminal of the agent

Every command of `kioku` except `admin` is refused with status 2 and `KIOKU_AGENT is not set; the launcher must say who is
calling` when the variable is not set. The hooks carry it in their command. The terminal of the agent (the shell that the agent
runs when it types `kioku brief`) does not, unless the tool puts it there. Each tool has its own way, and none needs a
launcher, a program in front of the tool or a line in a shell profile. The agent is the one of the tool and the house is the
one of its hooks, in the simple mode and in the multi mode.

| Tool | What gives its terminal `KIOKU_AGENT` and `KIOKU_HOME` | Who writes it |
|---|---|---|
| `claude-code` | The key `env` of its settings file, with the two variables (`KIOKU_HOME` only when the house is not the folder of the user). A key `env.KIOKU_AGENT` or `env.KIOKU_HOME` that the file already has with another value is refused: nothing is written and the cause is `exists and is not from this installer`. | `kioku admin install` |
| `antigravity` | The answer of `kioku hook antigravity pre-tool-use`: two lines in front of a line that holds an order of Kioku (see the platform `antigravity`). | The hook, with no setting |
| `opencode` | The hook `create.before` of the shell, which the plugin registers: it sets the two variables in `event.env`. | The plugin that `install` writes |

What the user already says is respected. In Antigravity the shell runs the two lines first, so an assignment or an `export` in
the line of the agent, and a variable that the shell already has, win. In OpenCode a variable that `event.env` already has is
not changed, and an assignment in the command wins because the shell applies it after the environment. In Claude Code a key
of the file with another value is refused and never overwritten.

An installation made by an earlier version of the program is brought up to date with `kioku admin sync --yes`, which
writes again, with a copy first, each entry that the program now writes in another way: the hooks of Claude Code and of
Antigravity and the plugin of OpenCode. `kioku admin uninstall` leaves nothing of any of this.

What was run: the answer of the hook of Antigravity to sample lines, and the line it gives run by `sh` with the real
program (`kioku health` answers `kioku ok` where it was refused); the text of the plugin of OpenCode run with `node` and
a stand-in `ctx`; the keys of `env` of Claude Code, written and refused; `sync` over a plugin of before; and real Linux
sessions after `kioku setup` in Claude Code 2.1.337, Antigravity 1.6.1 and OpenCode 2.4.4 (`--standalone`), where all
three ran `kioku health` in their terminal and saw `kioku ok`. What is not measured with the real tool: whether `env`
of Claude Code reaches a subagent, whether the terminal of an OpenCode session started through its shared service
(without `--standalone`) sees what the plugin hook sets, `KIOKU_SESSION` in the terminal of Antigravity (`run_command`
saw it unset), and which shell Antigravity uses on Windows. If a tool does not
give the variables, its terminal is refused with `KIOKU_AGENT is not set` and does not act as someone else.
