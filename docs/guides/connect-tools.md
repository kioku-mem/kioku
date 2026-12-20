# Connect the AI tools

The steps that put the memory to work in the AI tools of the machine for a house in a folder of your choice.

For somebody who wants a house in a chosen folder with the memory connected to the AI tools Kioku knows (eleven tools on
Linux and macOS, eight on Windows: Claude Code, Claude Desktop, Antigravity, OpenCode, Codex, Gemini CLI, VS Code and
Devin; with hooks in Claude Code, Antigravity, OpenCode and Codex, and the MCP server in the rest). Nothing is written before
step 3.

1. Put the two programs, `kioku` and `kioku-mcp`, in one folder, and have that folder in `PATH`. The install line does
   it with `KIOKU_NO_SETUP=1`, which keeps it from setting Kioku up in the home folder (see
   [Install](../start/install.md)).
2. Go to the folder that will be the house, the one above your projects, and look. `detect` says which tools it found,
   and `install` without `--yes` says every file it would write:

   ```sh
   cd ~/work
   kioku admin detect
   kioku admin install --home . --owner <your name>
   ```

3. Write it. Every settings file that changes is copied first, and the same command can be said again: the second time
   it writes nothing.

   ```sh
   kioku admin install --home . --owner <your name> --yes
   ```

4. Open one of the tools in the house and say hello. The house is new, so the agent runs a short first interview: it
   looks at the names of your folders and opens no file, asks three questions one at a time, shows you one command for
   each project to paste in your own terminal, from the house folder, and saves what the house is for.
5. Work. The agent reads `kioku brief` when a session starts, searches with `kioku search <words>` and saves with
   `kioku save`.

Later:

- The program moved or a new build replaced it: `kioku admin sync --yes`.
- To take it out: `kioku admin uninstall --yes`. The memory (the `.kioku` folder of the house) and the copies stay.
- Hooks of Kioku that somebody set up by hand are never doubled: the installer refuses and says how many it found.

The design of the installer is in [INSTALL-DESIGN.md](../INSTALL-DESIGN.md). Every command with its forms and options,
as the program says them, is in [the page of the commands](../reference/commands.md).
