# Uninstall and sync

How to take away what the installer wrote, and how to bring it up to date.

## Uninstall

`kioku admin uninstall [--only <platform>[,<platform>...]] [--yes]` takes away what `kioku admin install --yes` wrote, and
only that. It leaves the machine as it was and **does not delete the memory**. It reads the manifest of the installer and
does not open the house, so it works when the house is gone. Without `--yes` it shows what it would do, in the lines of
`install`, writes nothing and ends with `nothing was changed: add --yes to do it` (status 0). Without a manifest, and in a
second run, it says `nothing is installed` and ends with status 0. As every `admin` command, only the owner runs it.
`--only` limits the run to the platforms that it names; a name that is not a platform is refused with status 1.

```text
uninstall | 2 platforms | 5 files | manifest /srv/user/.config/kioku/install.json
platform claude-code | 2 files
file /srv/user/.claude/settings.json | restored | the file as it was before the install | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/claude-code/settings.json
file /srv/user/.claude/rules/kioku.md | removed | made by the installer | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/claude-code/kioku.md
platform antigravity | 3 files
file /srv/user/.gemini/config/hooks.json | removed | made by the installer | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/antigravity/hooks.json
file /srv/user/.gemini/config/mcp_config.json | removed | made by the installer | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/antigravity/mcp_config.json
file /srv/user/.gemini/config/rules/kioku.md | removed | made by the installer | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/antigravity/kioku.md
folder /srv/user/.gemini/config/rules | removed | made by the installer
folder /srv/user/.gemini/config | removed | made by the installer
folder /srv/user/.claude/rules | removed | made by the installer
folder /srv/user/.gemini | removed | made by the installer
command claude mcp remove kioku --scope user | ran
uninstalled | restored 1 | removed 4 | updated 0 | left 0 | folders 4 | by hand 0
memory | not touched | /srv/casa/.kioku | to delete it by hand: rm -r '/srv/casa/.kioku' | this cannot be undone
copies | kept | /srv/user/.config/kioku/backups | to delete them and the folder of the installer by hand: rm -r '/srv/user/.config/kioku'
```

What it does with each file of the manifest:

- A file that `install` wrote once, and that is still exactly what the installer wrote (its SHA-256 is the one of the
  manifest), goes back to the bytes it had: the copy that `install` made is put back byte for byte, with the mode that the
  file has. This is what takes away the change of indentation that `install` leaves when it writes a file. A file that the
  installer made goes away.
- A file that `install` wrote more than once (its record in the manifest has `"rewritten": true`) never comes back from a
  copy and is never deleted for matching its SHA-256: the user may have put things in it between the runs, and no copy has
  them. It is taken entry by entry, as a file that the user changed is. What the first run put in it stays the installer's
  after the second run: the record keeps each entry as ours (with the fingerprint of what is written now), keeps that the
  installer made the file and the folders it made, and keeps the copy of the first run, which is the file as it was before
  any install. A run of `install` that writes nothing (`unchanged`) does not change the record.
- A file that the user changed after the install loses only the entries whose value is still the one of the manifest; the rest
  stays as the user left it (the file is written again with two-space indentation). A key that the user added stays, and so
  does a key that the user already had with the very value that the installer writes. An object or a list that the removal
  leaves empty is taken away when the copy that `install` made (the file as it was before any install) shows that the user did
  not have it; one that the user already had stays, empty or not, and when the copy is not there or cannot be read nothing
  is taken away. In a file that the installer made there is no copy, and every one goes. A file that the installer made goes
  away when it is left with nothing.
- An entry that the user edited stays. The run takes away the rest, says `file <path> | left | edited since it was written |
  <place>` (the place of the entry, never its value; `whole file` for the plugin of OpenCode) and ends with status 1 and a
  refusal that counts the entries left. The entry stays in the manifest, so a later run says it again. A hook that was edited
  is told from a hook that was taken out by whether an item of its list still starts the program of the installer, or still
  names, by its path, a file that the installer wrote whole (the script of a hook of a package). Such a file stays too, with
  the line `file <path> | left | named by an entry that was left | whole file`, and stays in the manifest, so that the hook
  that stays does not start a file that is gone. An edited item that names neither is taken for one that the owner took out.
- A folder that the install made goes away when it is empty after that. A folder that was there before, or that holds a
  file of the user, stays.
- The papers are files of the installer: one still as it was written goes, with the folder `rules` that the install made,
  and one that the owner edited stays, with the line `left | edited since it was written | whole file`. The line of the paper
  in `instructions` of OpenCode goes as every entry does, and the items of the user stay.
- The server of Claude Code goes when the manifest says that the install added it (`ran`): last, after the manifest, the run
  starts `claude mcp remove kioku --scope user`, and the line says `command claude mcp remove kioku --scope user | ran`. Claude
  Code exits 1 both when it fails and when it has no such server, so after an exit 1 the run asks `claude mcp get kioku`, which
  exits 1 only when there is none: then the line says `not there | <what Claude Code answered>` and that is not a failure.
  When Claude Code still has the server, or cannot say, the line says `failed | <what it answered>` and the run, which already
  took the rest away, ends with status 1 and a hint: `claude mcp list` says whether Claude Code still has the server, and
  `claude mcp remove kioku --scope user` takes it out by hand. The manifest loses the server with the run, or with the last file
  of `claude-code`. A manifest of an older install, which left the command to be pasted, gets the line `command claude mcp
  remove kioku --scope user | to run by hand`, and no tool is started. Without `--yes` the line says `would run` or
  `to run by hand`, and nothing is started.

With `--yes` the run is all or nothing, as `install` is. It refuses, with status 1 and its cause, when the program runs as
root, when `HOME` is missing or is not a folder of the user, when a file is in a folder of another user, when another run
holds the lock and when the manifest was written by a newer version or is not a manifest. Then it takes the lock, keeps a
copy of each file it touches in a new folder of copies (`backups/<UTC stamp>-<n>`) before it touches it, writes each file by
a temporary file after checking its SHA-256, takes away the folders that are empty, and writes the manifest last (or takes it
away when it has no file left). When a step fails, the files go back to their bytes, the files and folders that the run took
away are made again, the copies of the run are taken away, the manifest is as it was, and the run ends with status 1 and the
hint `everything that this run changed was put back`.

The folder `.kioku` of the house, the agents that are registered and the folder of the copies are not touched. The folder of
the state, `~/.config/kioku`, stays too: it keeps the copies and the lock, and only the manifest goes. The last two lines say
where the memory and the copies are and how to delete them by hand; deleting the memory has no way back. When the manifest is
gone, nothing is installed any more, and the line of the copies deletes the whole folder of the state, copies and lock;
while a manifest is left (a run with `--only`), it deletes the copies alone. The line has the
`rm -r '<path>'` command only when the path is absolute and made of nothing but letters, digits and `_ . / + -`, which a
shell reads as it is; with any other letter (a quote, a space) the line shows the folder and says that it is removed by
hand, with no command, because what is pasted would not take away that folder.

## Sync

`kioku admin sync [--only <platform>[,<platform>...]] [--yes]` brings up to date what `kioku admin install --yes` wrote,
when the program or the house is not where the settings say it is (the program was moved or has a new version, the house
was moved). It reads the manifest of the installer, works out what `install` would write now for the agent of the
manifest and the program that runs, and puts it against the manifest and against the files. It does not open the house
and does not use the network; the only tool it starts is `claude`, with `--yes`, to put the server again (see below).
Without `--yes` it shows what it would do, in the lines of `install`, writes nothing and ends with `nothing was changed:
add --yes to do it` (status 0). Without a manifest it is refused with status 1 and a hint that names `kioku admin
install`; a platform that `--only` names and that is not installed is refused the same way. As every `admin` command,
only the owner runs it.

```text
sync | 2 platforms | 5 files | manifest /srv/user/.config/kioku/install.json
platform claude-code | 2 files
file /srv/user/.claude/settings.json | wrote | rewritten 6 | written again 1 | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/claude-code/settings.json
file /srv/user/.claude/settings.json | left | edited since it was written | hooks.SessionEnd
file /srv/user/.claude/rules/kioku.md | wrote | rewritten 1 | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/claude-code/kioku.md
platform antigravity | 3 files
file /srv/user/.gemini/config/hooks.json | wrote | rewritten 1 | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/antigravity/hooks.json
file /srv/user/.gemini/config/mcp_config.json | wrote | rewritten 1 | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/antigravity/mcp_config.json
file /srv/user/.gemini/config/rules/kioku.md | wrote | rewritten 1 | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/antigravity/kioku.md
command claude mcp add-json kioku --scope user | ran | backup /srv/user/.config/kioku/backups/20261205T104223Z-2/claude-code/.claude.json
note: opencode found, not installed; run kioku admin install --only opencode
synced | updated 5 | created 0 | unchanged 0 | left 1 | by hand 0 | manifest /srv/user/.config/kioku/install.json
```

What it does with each entry that the manifest has:

- An entry that is still as `install` wrote it, and that `install` would write differently now, is written again in its place:
  a key takes its new value and a hook group takes the place of the old one, so that there is one entry for each thing and
  never the old one beside the new one. The line says `rewritten <n>`.
- An entry that is not in its file any more is written again: a key, a hook group, or the whole file (the file is made again,
  with its folders if they are gone). The line says `written again <n>`, or `created`.
- An entry that the user edited stays as the user left it. The run writes the rest, says `file <path> | left | edited since it
  was written | <place>` (the place, never the value; `whole file` for the plugin of OpenCode) and ends with status 1 and a
  refusal that counts the entries left. A hook group that is not in its list as `install` wrote it is an edited one when an
  item of its list still starts the program that the manifest has, and a missing one when none does, as in `uninstall`. The
  entry stays in the manifest, and the manifest keeps the program and the house that it had while any entry is left, because
  the edited hooks still start the old program; a later run says the entries again.
- Nothing is added that the manifest does not have. A platform that is on the machine and was not installed gets the line
  `note: <platform> found, not installed; run kioku admin install --only <platform>`; a hook that a newer program has and the
  manifest has not is not added. A key of the user that is not an entry of the manifest is never touched.
- When every entry is up to date, every file says `unchanged`: no lock, no copy, the manifest is not touched, and the status
  is 0.

The program is the one that runs, and the house is the one that the command finds, as every command does (`KIOKU_HOME`, or the
folders above where it runs); when it finds none, the one of the manifest. The agent of each platform and the place of each
file are the ones of the manifest. The papers are whole files of the installer, so a moved program writes them again with its
new path. When the program or the house changed and the install added the server of Claude Code (`ran` in the manifest), the
plan says `command claude mcp add-json kioku --scope user | would run` with the new server under it, and `--yes` copies
`.claude.json`, has Claude Code take the old server out with `claude mcp remove kioku --scope user` and add the new one with
`claude mcp add-json`, after the files and before the manifest; the line says `ran | backup <path>`. A server that the owner
already took out (`remove` exits 1 and `claude mcp get kioku` exits 1) is only added. When a command fails the files go back
and the run ends with status 1; when the old server was taken out and the new one was not added, the hint gives the
`add-json` command to paste. A manifest of an older install, which left the command to be pasted, still gets the line
`command claude mcp add-json kioku '<json>' --scope user | to run by hand`, and nothing is started. A run
with `--only` that leaves an installed platform out is refused when the program or the house changed, because the manifest
holds one program and one house for all: run it without `--only`.

With `--yes` the run is all or nothing, with the code of `install`. It refuses, with status 1 and its cause, when the program
runs as root, when `HOME` is missing or is not a folder of the user, when a file is in a folder of another user, when another
run holds the lock, when the manifest was written by a newer version or is not a manifest, and when a file of the manifest has
a form that the installer does not read (the causes of `install`). Then it takes the lock, keeps a copy of each file it
touches in a new folder of copies before it touches it, writes each file by a temporary file after checking its SHA-256, and
writes the manifest last. A file that it writes is in the manifest as written more than once (`"rewritten": true`), with its
entries as ours, the old entry of a hook group changed for the new one, and the copy of the first run, so that `uninstall`
after a `sync` takes it entry by entry and leaves what the user has. When a step fails, the files go back to their bytes, the
copies and the folders of the run are taken away, the manifest is as it was, and the run ends with status 1 and the hint
`everything that this run changed was put back`.
