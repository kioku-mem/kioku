# Install with an agent

The steps that an AI agent follows when somebody tells it "install Kioku": put the programs, install them in every tool of
the machine, check that every piece is there, and what to do when the machine already has another memory.

This page is written for the agent. Each step is a command and the answer it has to give. When an answer is not the one
written here, stop, show it to the person and ask; do not try another way around it. The answers below come from a run on a
Linux machine whose home folder is `/srv/user`, with the three tools in `/usr/local/bin`; on another machine the paths differ.

## The rules

These hold in every step, and they come before anything else on this page.

- **Ask before anything that writes, deletes, copies or sends.** Say what the command will do, and run it only after a yes.
  A yes for one step is not a yes for the next one.
- **Never delete, turn off or change another memory** unless the person said yes to that, and then only the way its own
  documentation says.
- **Never read or print keys, tokens or `.env` files.** The settings of a tool can hold keys: show names of entries, never
  their values.
- **Never send anything out of the machine**: no memory, no settings file, no output of a command.
- **Never write the settings of a tool by hand.** The installer writes them, after a copy of each file.
- **Never run `kioku admin uninstall`, `rm` or a command of another memory that removes something** unless the person
  asked for it in this conversation.
- **A refusal is an answer.** When a command ends with status 1, read its `kioku:` line and its `hint:` lines to the person
  and wait.

## 1. Put the programs

Ask first: this downloads the two programs, `kioku` and `kioku-mcp`, and puts them in `~/.local/bin`; when that folder
is not in `PATH`, it also adds three lines to the profile of the shell that put it there (see
[Install](../start/install.md#the-folder-of-the-programs-in-path)), unless `KIOKU_NO_PATH=1` is given too.
`KIOKU_NO_SETUP=1` keeps the line from setting Kioku up by itself in the home folder: on this page the person chooses
the house, and each step that writes waits for a yes.

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | KIOKU_NO_SETUP=1 sh
```

Its last lines say where the programs are. The command they name, `kioku setup`, is the install with nothing asked: do
not run it on this page.

```text
kioku install: installed kioku and kioku-mcp in /srv/user/.local/bin
kioku install: /srv/user/.bashrc now puts /srv/user/.local/bin in PATH
kioku install: open a new terminal and kioku works there; in this one, call the programs by their full path
kioku install: next, to put Kioku in your AI tools: /srv/user/.local/bin/kioku setup
```

When the folder was not in `PATH`, the shell you run commands in still does not know `kioku`: use its full path in every
command below. Check:

```sh
kioku --version
```

```text
kioku 0.1.0
```

## 2. Look at the machine

```sh
kioku admin detect
```

It only reads: it starts no tool and writes nothing. It says which tools it found and, in `note:` lines, whether the
settings of a tool already have another memory:

```text
detect | 11 platforms | 3 found
claude-code | found | program /usr/local/bin/claude | config /srv/user/.claude
antigravity | found | program /usr/local/bin/agy | config /srv/user/.gemini/config
opencode | found | program /usr/local/bin/opencode
claude-desktop | absent
codex | absent
gemini-cli | absent
cursor | absent
vscode | absent
devin | absent
kiro | absent
pi | absent
note: another memory is set up in /srv/user/.claude.json: engram
note: another memory is set up in /srv/user/.gemini/config/hooks.json: engram
```

- `found`: the program of the tool is there (or, for tools detected by their folder alone, its settings folder is there);
  the install takes it.
- `config-only`: only the settings folder is there; the install leaves it out unless `--only` names it.
- `program-only`: only a program with a name that other programs have too (`grok` for Cursor, `pi` for Pi) is there;
  the install leaves it out unless `--only` names it.
- `absent`: neither.
- `note: another memory is set up in <file>: <name>`: another memory is already plugged into that tool. Ask the person
  now the question of "Another memory" below. Installing Kioku does not touch the other memory, so the answer does not
  change steps 3 to 5.

## 3. Ask, then preview

Ask the person three things:

1. Which folder is the house: the folder of the memory, usually the one above their projects.
2. Their name as the owner of the house: lowercase letters, digits, `-` and `_`.
3. The name of the agent that works for them in the tools, or the default `assistant`.

Then show the plan. Without `--yes` nothing is written:

```sh
kioku admin install --home <house folder> --owner <owner> --agent <agent>
```

Each `file` line is followed by the `hook` and `server` lines that it would add; they are left out here:

```text
install | mode simple | agent assistant | 3 platforms
house | would open | /srv/user/house | owner ana
agent | would register | assistant
platform claude-code | found | program /usr/local/bin/claude | config /srv/user/.claude
file /srv/user/.claude/settings.json | would create
file /srv/user/.claude/rules/kioku.md | would create
command claude mcp add-json kioku --scope user | would run
platform antigravity | found | program /usr/local/bin/agy | config /srv/user/.gemini/config
file /srv/user/.gemini/config/hooks.json | would update | key kioku | would back up
file /srv/user/.gemini/config/mcp_config.json | would create
file /srv/user/.gemini/config/rules/kioku.md | would create
platform opencode | found | program /usr/local/bin/opencode
file /srv/user/.config/opencode/plugins/kioku/index.js | would create
file /srv/user/.config/opencode/kioku-rules.md | would create
file /srv/user/.config/opencode/opencode.json | would create
note: another memory is set up in /srv/user/.gemini/config/hooks.json: engram
plan | update 1 | create 7 | unchanged 0 | run 1
nothing was changed: add --yes to do it
```

Show the person every `file` line and the `command` line, and ask for a yes. A line that starts with `kioku:` is a
refusal: read it and its `hint:` lines to the person and stop.

## 4. Install

After the yes, the same command with `--yes`:

```sh
kioku admin install --home <house folder> --owner <owner> --agent <agent> --yes
```

```text
install | mode simple | agent assistant | 3 platforms
house | opened | /srv/user/house | owner ana
agent | added | assistant
platform claude-code | found | program /usr/local/bin/claude | config /srv/user/.claude
file /srv/user/.claude/settings.json | created
file /srv/user/.claude/rules/kioku.md | created
command claude mcp add-json kioku --scope user | ran | backup /srv/user/.config/kioku/backups/20261217T005811Z-1/claude-code/.claude.json
platform antigravity | found | program /usr/local/bin/agy | config /srv/user/.gemini/config
file /srv/user/.gemini/config/hooks.json | wrote | key kioku | backup /srv/user/.config/kioku/backups/20261217T005811Z-1/antigravity/hooks.json
file /srv/user/.gemini/config/mcp_config.json | created
file /srv/user/.gemini/config/rules/kioku.md | created
platform opencode | found | program /usr/local/bin/opencode
file /srv/user/.config/opencode/plugins/kioku/index.js | created
file /srv/user/.config/opencode/kioku-rules.md | created
file /srv/user/.config/opencode/opencode.json | created
note: another memory is set up in /srv/user/.gemini/config/hooks.json: engram
installed | files 8 | commands 1 | manifest /srv/user/.config/kioku/install.json
```

The last line has to start with `installed |`. Every file that changed was copied first to the folder that its `backup`
names.

## 5. Check that everything is there

Run each command and compare. Anything else is a failure: show it to the person.

The plan again, without `--yes`. Every `file` line and the `command` line say `unchanged`, and the `plan` line counts
nothing to do:

```sh
kioku admin install --home <house folder> --agent <agent>
```

```text
install | mode simple | agent assistant | 3 platforms
house | exists | /srv/user/house
agent | registered | assistant
platform claude-code | found | program /usr/local/bin/claude | config /srv/user/.claude
file /srv/user/.claude/settings.json | unchanged
file /srv/user/.claude/rules/kioku.md | unchanged
command claude mcp add-json kioku --scope user | unchanged
platform antigravity | found | program /usr/local/bin/agy | config /srv/user/.gemini/config
file /srv/user/.gemini/config/hooks.json | unchanged
file /srv/user/.gemini/config/mcp_config.json | unchanged
file /srv/user/.gemini/config/rules/kioku.md | unchanged
platform opencode | found | program /usr/local/bin/opencode | config /srv/user/.config/opencode
file /srv/user/.config/opencode/plugins/kioku/index.js | unchanged
file /srv/user/.config/opencode/kioku-rules.md | unchanged
file /srv/user/.config/opencode/opencode.json | unchanged
note: another memory is set up in /srv/user/.gemini/config/hooks.json: engram
plan | update 0 | create 0 | unchanged 8 | run 0
nothing was changed: add --yes to do it
```

The memory answers, as the agent. Without `KIOKU_AGENT` it refuses with status 2:

```sh
KIOKU_AGENT=<agent> kioku health
```

```text
kioku ok | memories 0 | current 0 | jots 0
```

The opening that a session gets, for the drawer `home`, which is the house folder:

```sh
KIOKU_AGENT=<agent> kioku brief --drawer home
```

```text
new house | nothing is saved yet | the first interview follows
kioku ok | memories 0 | current 0 | jots 0
drawer home (chosen with --drawer) | Home | you enter as assistant
```

When Claude Code is on the machine, its own command says that it has the server: `claude mcp get kioku` ends with status 0
and names the program `kioku-mcp`. When the server is missing it ends with status 1.

Last, ask the person to open one of the tools in the house folder and say hello. The house is new, so the agent of that
session runs a short first interview.

## Another memory

When `kioku admin detect` printed a `note:` line, ask the person, in these words or close to them:

> Your <tool> already has another memory, <name>. Do you want to keep both, or bring what it has into Kioku and then take
> it out? Keeping both works, but each session then gets two openings and two sets of instructions that may disagree.

### Keep both

Nothing more to do. Do not touch the other memory.

### Bring it across and take it out

Do these steps in this order, and do not skip one. Nothing of the other memory is deleted before step 5.

1. **Read what it has, without changing it.** Use the other memory's own way to list or export its memories (its tool for
   the assistant, or its command), the one that only reads. Never open its database file. If it has no way that only
   reads, stop and ask the person.
2. **Show the person what would come across**: how many memories, and for each one its title or first line, its date and
   its number in the other memory. Leave out anything that looks like a key or a token, and say that you left it out.
   Ask which ones come across: all, some or none.
3. **Bring each one with `kioku save`**, one memory per command, as the agent of the house, in the drawer `home` or in the
   drawer of its project. The body keeps the text and ends with one line that says where it came from and when it was
   written:

   ```sh
   KIOKU_AGENT=<agent> kioku save --drawer home --kind knowledge -- "<title>" "<text>

   Brought from <memory> <its number>, written <its date>."
   ```

   For a memory of engram, add `--origin engram:<its number>`: Kioku keeps that origin, and `kioku search
   engram:<number>` finds it later. No other origin is accepted.

   ```text
   saved #1 | drawer home | loose | kind knowledge
   names: none of its words is a thing of home
   ```

   When `save` stops because a memory of the house is alike (status 4), show both to the person. With their yes, run the
   same command with the `--new <ticket>` that the answer gives; otherwise leave that one out.
4. **Check that each one arrived.** For engram, search by its origin; for another memory, by the words of its title:

   ```sh
   KIOKU_AGENT=<agent> kioku search engram:12
   ```

   ```text
   search for origin engram:12 in every drawer except personal and system
   #1 | knowledge | yours | 2026-12-17 | drawer home | The test server runs on port 8080
   > The test server runs on port 8080, not 80.
   >
   > Brought from engram 12, written 2026-11-02.
   ```

   Count: the memories that came across have to be as many as the person chose. Tell the person the count, and which ones
   are missing, if any.
5. **Only now, and only after the person says yes again, take the other memory out**, the way its own documentation says
   (its uninstall command, `claude mcp remove <name>` for a server of Claude Code, and so on). Do not delete its stored data
   unless the person asks for that too; offer to leave it where it is. Then run `kioku admin detect` again: the `note:`
   line of that memory is gone.

Not tested: taking a real memory out, and the `detect` that follows it. The steps of this section were run with Kioku only;
how each other memory lists, exports and removes itself is in its own documentation, and differs from one to another.

## What the agent never does

- Delete, move or edit a file of the person, of a tool or of another memory without a yes for that exact step.
- Read or show keys, tokens, `.env` files or the values of a settings file.
- Send a memory, a file or an output anywhere outside the machine.
- Edit the settings of a tool by hand, or run the installer with `--adopt` without the person asking.
- Run `kioku admin uninstall` or remove another memory because a step failed.
- Bring a memory across without showing it to the person first.

To take Kioku out later, see [Uninstall and sync](uninstall-and-sync.md). How the installer works is in
[Detect and install](install-in-tools.md).
