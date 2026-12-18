# Changelog

What changed in each version of Kioku for somebody who uses it, the newest first. No version is handed out without
its section here: a check of the repository refuses a workspace version that has none, and the notes of each release
are its section.

## 0.1.0

- The first version that is handed out: the `kioku` program and the `kioku-mcp` server for assistants.
- Memories kept in drawers, never edited or deleted: a new one replaces the old one, which stays with who, when and
  why.
- Tasks with their whole cycle, the map of things and the search by words.
- The installer for Claude Code, Antigravity and OpenCode: `kioku admin install` shows what it would write, and
  writes it with `--yes`.
- `install.sh` puts both programs on a Mac or on a 64-bit Linux with one line, after it checks the sum of the
  package.
- Linux on 64-bit ARM has a static package of its own, `kioku-linux-aarch64.tar.gz`, which `install.sh` picks on that
  processor.
- Each release carries `kioku.rb`, a Homebrew formula for that version with the address and the sum of each package.
- `kioku admin detect` also says, in `note:` lines, when the settings of a tool already have another memory set up,
  by a server, a hook or a plugin. It reads only the settings of the tools: it never opens, starts or changes the
  other memory.
- After a whole `kioku admin uninstall`, the line of the copies gives the command that removes the whole folder of the
  installer, copies and lock, so that nothing of the installer is left once the copies are removed.
- The hooks have no syntax of a shell in front of the program: `kioku hook` takes who calls in `--agent` and the house
  in `--home`, Claude Code starts the program with its words, Antigravity gets the program and the house in double
  quotes, and the house is not written when it is the home folder. A path with a space now fits, and a hook no longer
  answers by itself when the program is missing: run `kioku admin uninstall` before taking the program away.
- `kioku setup` puts Kioku in every tool that it finds, with nothing asked: the memory in the home folder, the user of
  the system as its owner and one agent, `assistant`, in every tool. It says what it did in plain words. The hooks are
  written only on Linux and only in Claude Code, Antigravity and OpenCode, where they were tried with the tool; the
  other tools, and every tool on macOS and Windows, reach the memory when the agent asks for it. A tool whose settings
  have a problem that is seen before anything is written is left as it was and the others are connected; its line says
  why, and the command ends with status 1. `kioku setup --list` says where the memory is and each setting that changed,
  with its copy, or before setup the plan of what it would change; `kioku setup --undo` takes Kioku out of every tool,
  turns their own memory on again and keeps the memory and the copies. `kioku setup --other` shows the lines that
  connect a tool Kioku does not know, with the whole path of `kioku-mcp`, since a desktop application does not have the
  folder of the program in its `PATH`. When a write fails after the first one, `kioku setup` puts everything back as
  `admin install` does and says it in plain words: the tool, the cause (read-only, changed while Kioku was writing, the
  disk is full) and that everything is back, with no path unless a setting could not be put back. Run from programs in
  another folder than the one that set Kioku up, `kioku setup` brings the settings that it put to the programs that run
  now, as `kioku admin sync --yes` does, names the new folder and ends with 0; it no longer says that the person changed
  them by hand.
- `kioku admin detect` has a state `program-only`, for a tool of which only a program with a name that other programs
  have too was found (`grok` for Cursor, `pi` for Pi): without its folder of settings the tool is not taken as found, and
  `kioku setup` does not connect it.
- A `kioku hook` line that is not understood, such as an option that the program does not know, ends with status 1 and
  never with 2, which in Claude Code would refuse the message of the person.
- On Windows `kioku setup` finds `kioku-mcp.exe` next to `kioku.exe`, takes the memory in the folder of the user as its
  own when the line runs again, and shows and writes every path with `/` and without the long form `\\?\`. It knows six
  tools there: Claude Code, Claude Desktop, Codex, Gemini CLI, VS Code and Devin.
- In a house with no drawer of a repository, `kioku brief` from a folder that is not the root of the house says
  `no drawer holds this folder` where it said `from the root of the house`; it still opens the drawer of the root.
- The install line is the whole install: after they put the two programs, `install.sh` and `install.ps1` run
  `kioku setup` from the home folder and end with its status, so nobody has to type a command that the terminal does
  not know yet. `KIOKU_NO_SETUP`, set to anything, keeps the line to the two programs, for a house that
  `kioku admin install` sets up.
- After the install line, a new terminal knows `kioku`. When the folder of the programs is not in `PATH`, `install.sh`
  adds the line that puts it there to the profile of the shell that `SHELL` names, between `# kioku-managed begin` and
  `# kioku-managed end`: `~/.zshrc`, `~/.bashrc` on Linux, `~/.bash_profile` on a Mac, or
  `~/.config/fish/conf.d/kioku.fish`. `install.ps1` adds the folder to the `Path` of the user. Neither writes it twice,
  the last line says to open a new terminal, and `KIOKU_NO_PATH`, set to anything, leaves the profile and the `Path` as
  they are. To take it away, delete the three lines from the profile, or the folder from the `Path` of the user.
