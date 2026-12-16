# Packages

How a package puts its own files, settings, requirements and checks in the same run as Kioku.

`kioku admin install --package <folder>` puts, in the same run as the files of Kioku, the files and the settings of a package:
a folder of files with a list at its top, `kioku-package.json`, that says where each file goes in each platform and what goes
into the file of settings of each platform. Another project uses it to put its own agent (papers, skills, scripts, hooks) on a
machine, with one manifest and one uninstall. The program writes what the list says and judges none of it: it is not a guard.
A relative folder is taken from the folder where the command runs.

The list is JSON:

```json
{
  "format": 1,
  "name": "review-kit",
  "files": [
    {
      "source": "skills/review/SKILL.md",
      "agents": ["claude-code", "antigravity", "opencode"],
      "target": "skills/review/SKILL.md"
    },
    {
      "source": "bin/gate.sh",
      "agents": ["claude-code", "antigravity"],
      "target": "review-kit/gate.sh",
      "executable": true
    }
  ],
  "settings": [
    {
      "agent": "claude-code",
      "file": "settings.json",
      "place": ["hooks", "PreToolUse"],
      "items": [
        {
          "matcher": "Bash",
          "hooks": [
            {"type": "command", "command": "{{agent_dir}}/review-kit/gate.sh", "timeout": 10, "onFailure": "block"}
          ]
        }
      ]
    },
    {
      "agent": "antigravity",
      "file": "hooks.json",
      "place": [],
      "keys": {
        "review-kit": {
          "PreToolUse": [
            {"matcher": "run_command", "hooks": [{"type": "command", "command": "{{agent_dir}}/review-kit/gate.sh"}]}
          ]
        }
      }
    },
    {
      "agent": "opencode",
      "file": "opencode.json",
      "place": ["permissions"],
      "items": [{"action": "shell", "resource": "rm *", "effect": "ask"}]
    }
  ]
}
```

The fields, all of them needed unless the line says otherwise:

- `format`: the form of the list, `1`. A bigger number is refused: it was written for a newer program.
- `name`: the name of the package, as the manifest and the lines of the plan say it.
- `files`: a list, empty or not. Each entry is one file (there is no kind for a folder): `source` is where it is in the package,
  `target` where it goes, from the folder of the settings of each platform (`~/.claude` or `--claude-dir` for `claude-code`,
  `~/.gemini/config` for `antigravity`, `~/.config/opencode` for `opencode`), and `agents` the platforms it goes to, from
  `claude-code`, `antigravity` and `opencode`. Both paths are relative and made of names only: no `/` at the start, no `.`, no
  `..`. Its bytes are copied as they are, text or not. `executable` is optional: `true` gives the file mode 755; without it, or
  with `false`, the file gets 644, whatever the mode of the file in the package. `fill` is optional: `true` fills the marks of
  the file before it is written (see "What a package asks, and how it checks itself" below).
- `settings`: a list, empty or not. Each entry is for one platform (`agent`) and one file of settings that the installer
  already writes for it (`file`): `settings.json` for `claude-code`, `hooks.json` for `antigravity` and `opencode.json` for
  `opencode` (which is the `opencode.json` or the `opencode.jsonc` that the installer uses). `place` is the list of the names of
  the objects to go through from the top of the file, `[]` for the top itself. Then either `keys`, an object whose keys are put
  in the object at `place`, or `items`, a list whose items are put at the end of the list at `place` (which cannot be the top).
  A name of the place or of a key cannot be empty or have a dot, because the manifest writes places with dots. The values go
  as they are, whole: a hook with a field that the program does not know is written with it.
- In every text inside the values of `settings` (not in the names), `{{agent_dir}}` becomes the absolute path of the folder
  of the settings of that platform, so a hook can name a script that the package put there, and `{{answer.<id>}}` becomes an
  answer (see "What a package asks, and how it checks itself" below). In a file, a mark is replaced only when the file asks to
  be filled. Other fields of the list are not read.

What the run does with it:

- The plan shows each file of the package with the line of every file (`file <path> | would create`) and, under it,
  `  package <name> | from <source>`. Each entry of the settings is a line under the file of settings:
  `  package <name> | key <place>.<key> | <JSON>` or `  package <name> | item <place> | <JSON>`, with the mark already
  replaced. The settings of the package are added to the entries of Kioku in that file, and the file is written once.
- What the package has for a platform that the run does not take (not found, or left out by `--only`) is not written, and a
  line says so: `note: the package <name> has <n> files and <n> settings for <platform>, which this run does not take, so
  they are not written`.
- What is there already is judged as for the files of Kioku: a file that is there with the same bytes is `unchanged`, is not
  written and is not recorded, so `uninstall` leaves it; a file that is there with other bytes is refused with `exists and is
  not from this installer`; a key that is there with another value is refused the same way.
- With `--yes` the run is all or nothing: a file or an entry of the package that is refused stops the whole run before any
  write, the files of Kioku included, and a write that fails puts everything back.
- The manifest says which package was put, `"package": {"name": "<name>", "sha256": "<SHA-256 of the bytes of the list>"}`,
  and records each file and each entry of the package as it records its own, without values. `uninstall` takes them away by
  the same rules: a file or an entry that the owner changed stays, with its `left` line.
- `sync` brings the entries of Kioku up to date and leaves the files and the settings of the package as they are. Bringing a
  package up to date is not done: a run with a package whose name or list is not the one in the manifest is refused, with the
  hint to uninstall first.

A package that is not right is refused whole, with or without `--yes`, before anything else is planned, with one line:
`kioku: the package in <folder> is refused: <what>`. The causes: the folder has no `kioku-package.json`; the list is not
JSON; its `format` is bigger than 1; a field is missing or has the wrong kind; an agent is not one of the three; a file of
settings is not the one of its platform; a name of a place or a key is empty or has a dot; a source is not in the package; a
source or a target is absolute or has `.` or `..`; a source leads out of the package by a link, or a target leads out of the
folder of its platform by a link; two files go to the same place in one platform (a file of Kioku included, like
`settings.json`).

## What a package needs on the machine

A package can say what has to be on the machine before it is installed (a program that its scripts run, or the program of a
platform itself), and how to put it when it is missing. With that, one command on an empty machine leaves everything in place.
The program does not know what a requirement is: it runs the commands that the list gives. It holds no address of any installer
and asks nothing.

The list has one more key, `requires`, which may be missing (a list without it works as before, and `format` stays 1):

```json
"requires": [
  {
    "name": "node",
    "check": ["/bin/sh", "{{package_dir}}/requires/node.sh", "--check"],
    "install": {
      "linux": ["/bin/sh", "{{package_dir}}/requires/node.sh"],
      "macos": ["/bin/sh", "{{package_dir}}/requires/node.sh"]
    }
  },
  {
    "name": "opencode",
    "provides": "opencode",
    "check": ["/bin/sh", "{{package_dir}}/requires/opencode.sh", "--check", "{{user_dir}}"],
    "install": {"linux": ["/bin/sh", "{{package_dir}}/requires/opencode.sh", "{{user_dir}}"]}
  }
]
```

The fields of each requirement, all of them needed unless the line says otherwise:

- `name`: a text that is not empty, and that no other requirement of the list has. The lines and the manifest say it.
- `check`: the command that says whether it is there: it is there when the command ends with status 0.
- `install`: an object with, for each system, the command that puts it: `linux`, `macos` or `windows` (the program reads
  `windows` and does not run on Windows yet). A system that is not there means the requirement cannot be put on it.
- `agents`, optional: the platforms it is for, from `claude-code`, `antigravity` and `opencode`. Without it, it is for any run.
- `provides`, optional: the platform whose program it puts. The requirement is then for that platform alone, and cannot have
  `agents` too.

A command is a list of texts that is not empty: the first is the program, the rest its words. No shell reads it, so a pipe or
a `~` means nothing unless the command starts a shell itself. The program is looked for in the `PATH` of the run, so a path
that starts with `/` is the sure way. The command gets nothing on its input. In each text of a command these marks are
replaced, inside a longer text too:

| Mark | Becomes |
|---|---|
| `{{package_dir}}` | The absolute path of the folder of the package, once its links are followed. |
| `{{user_dir}}` | The home folder of the user who runs the command (`HOME`). |
| `{{house_dir}}` | The house of the run: the one of `--home`, or the one that the command finds. |
| `{{agent_dir}}` | The folder of the settings of the platform, only in a requirement for one platform (one name in `agents`, or `provides`). In any other requirement it is refused. |
| `{{answer.<id>}}` | The answer to the question `<id>` of the package (see "What a package asks, and how it checks itself" below). |

What the run does with them, before it plans any file:

- It looks only at the requirements of the platforms that it takes (and at the ones for any platform); a requirement for a
  platform that is not taken is not looked at, and has no line. They go in the order of the list.
- Without `--yes` it runs only each `check`, and says one line for each: `require <name> | there`, or
  `require <name> | missing | would run <command>`. No command that puts runs.
- With `--yes`, for each one that is missing it says `require <name> | missing | running <command>`, runs the command of this
  system with each line that it writes (on its output or on its errors) shown as `  said | <line>`, and runs `check` again:
  `require <name> | put` when it is there now.
- A requirement that is still missing after its command, or that has no command for this system, stops the run there:
  `kioku: the requirement <name> is still missing after <command> ran`, or `kioku: the requirement <name> is missing and has no
  command to put it on <system>` (the second one without `--yes` too), status 1, and nothing of Kioku or of the package is
  written. What the commands of the requirements before it put stays, and a `hint:` line names them.
- A command that does not end in ten minutes is stopped and counts as missing (`... did not end in 600 seconds and was
  stopped`). `KIOKU_REQUIRE_DEADLINE`, whole seconds from 1 to 600, lowers it; any other value of it is not read. Only the
  program that the list names is stopped: a program that it started and left running is not.
- The requirements come before the plan, so their lines come before the line `install | ...`, and a run that is refused later
  (a file that is not the installer's) keeps what they put.
- A platform that `--only` names and that is not on the machine is taken when a requirement `provides` it: the preview says what
  would put it and plans its files, and with `--yes` the machine is looked at again after the requirements, so the platform is
  found where the command left its program (in `PATH` or in its default place, see Detect). Without such a requirement it is
  refused as before.
- The manifest keeps the name of each requirement that a run put, `"requirements_put": ["<name>", ...]`. A second run finds
  them there and runs no command that puts. `kioku admin uninstall` takes no program away: it says
  `requirements | left on the machine | <names> | uninstall takes no program away`.

A list of requirements that is not right refuses the whole package, as any other fault of the list, before any command runs:
`requires` that is not a list; a requirement without `name` or without `check`; a command that is not a list of texts, or is
empty; a system or a platform that is not known; `agents` together with `provides`; `{{agent_dir}}` in a requirement that is
not for one platform; two requirements with one name.

## What a package asks, and how it checks itself

A package can ask the person who installs it a few things (a name, a language, a folder) and put the answers in its files,
and it can say how to check, once everything is written, that what it put works. The program asks nothing on the screen: the
answers come on the command line, one `--answer <id>=<value>` for each question. It does not know what a check tries: it runs
the command that the list gives and compares what comes out with what the list wants.

The list has two more keys, `questions` and `checks`, both of them lists that may be missing (`format` stays 1), and a file of
`files` may ask to be filled with `"fill": true`. A whole example, the made-up package of the tests
(`crates/kioku-cli/tests/fixtures/answers`):

```json
{
  "format": 1,
  "name": "greeter",
  "questions": [
    {
      "id": "name",
      "text": {"en": "What is your name?"}
    },
    {
      "id": "language",
      "text": {"en": "Which language should the agent speak?"},
      "default": "en",
      "choices": ["en", "es"]
    }
  ],
  "files": [
    {
      "source": "paper/greeter.md",
      "agents": ["claude-code", "opencode"],
      "target": "greeter/greeter.md",
      "fill": true
    },
    {
      "source": "paper/raw.md",
      "agents": ["claude-code"],
      "target": "greeter/raw.md"
    }
  ],
  "settings": [
    {
      "agent": "claude-code",
      "file": "settings.json",
      "place": ["env"],
      "keys": {"GREETER_LANGUAGE": "{{answer.language}}"}
    }
  ],
  "checks": [
    {
      "name": "greets",
      "agents": ["claude-code"],
      "command": ["/bin/sh", "{{package_dir}}/checks/greet.sh", "{{agent_dir}}/greeter/greeter.md"],
      "input": "hello\n",
      "status": 0,
      "contains": "Greet"
    }
  ]
}
```

The fields of a question, all of them needed unless the line says otherwise:

- `id`: letters, digits and dashes, and no other question of the list has it. `--answer <id>=<value>` answers it, and the mark
  `{{answer.<id>}}` becomes the answer.
- `text`: an object with the question in one language or more, each as the code of the language and the text.
- `default`, optional: the answer when the command line gives none.
- `choices`, optional: the answers that are valid, a list of texts. The default has to be one of them.

The answers:

- `--answer <id>=<value>` goes once for each question, and only with `--package`. Without `=`, or without `--package`, the
  command is badly written (status 2).
- A question without an answer and without a default refuses the run, the preview too, before any command of the package
  runs, with one line for each, with its texts:

  ```text
  kioku: the package greeter asks questions that have no answer and no default
  question name | en: What is your name?
  hint: give each one with --answer <id>=<value>
  ```

- An answer to a question that the package does not ask (`--answer <id> names no question of the package <name>`), an answer
  out of the choices of its question (`--answer <id> is <value>, which is not one of <choices>`), and an answer given twice
  are refused (status 1).

A file with `"fill": true` is filled before it is written; without it, or with `false`, its bytes are copied as they are,
whatever they hold. A filled file has to be text in UTF-8. A mark is `{{`, a name made of letters, digits, `_`, `.` and `-`,
and `}}`; anything else between braces is left as text. The marks of a filled file:

| Mark | Becomes |
|---|---|
| `{{package_dir}}` | The absolute path of the folder of the package, once its links are followed. |
| `{{user_dir}}` | The home folder of the user (`HOME`). |
| `{{house_dir}}` | The house of the run. |
| `{{agent_dir}}` | The folder of the settings of the platform that the file goes to; in a file that goes to several platforms, the folder of each one. |
| `{{owner_name}}` | The name of the owner of the house. |
| `{{agent_name}}` | The agent that the platform starts (in the multi mode, the agent of each platform). |
| `{{answer.<id>}}` | The answer to the question `<id>`, or its default. |

A mark in a filled file that is none of these, or a filled file that is not text in UTF-8, refuses the whole package, with the
mark and the file: `the file <source> has the mark {{<name>}}, which is not a mark of a filled file`. In the values of
`settings` and in the commands of `requires` and `checks`, `{{answer.<id>}}` becomes the answer too, after the other marks;
there a mark that is not known is left as it is.

What is kept, and a second run:

- The record of a filled file in the manifest has the SHA-256 of what was written, as for any file.
- The manifest says which questions were given an answer on the command line, never the answers: `"answered": ["name"]`. A run
  with the package writes it; a run that writes nothing leaves the manifest as it is.
- The same answers again write nothing: every file is `unchanged`. Other answers write again a filled file that the installer
  wrote and that nobody changed since: the plan says `would update | filled again | would back up`, and the copy is taken
  first. A filled file that the owner changed is refused with `exists and is not from this installer`, as any file.
  `uninstall` takes a filled file that was written again as any file written more than once, and `sync` does not touch it.

The fields of a check, all of them needed unless the line says otherwise:

- `name`: a text that is not empty. The line of the check says it.
- `agents`, optional: the platforms it is for. Without it, it is for any run; a check for a platform that the run does not take
  does not run.
- `command`: a list of texts that is not empty, as a command of a requirement, with the same marks (`{{agent_dir}}` only in a
  check for one platform) and the answers.
- `input`, optional: a text that the command gets on its input. Without it, the input is empty.
- `status`: the number that the command has to end with.
- `contains` and `lacks`, optional: a text that the output of the command has to have, and a text that it cannot have. The
  output is what the command writes on its output and on its errors, together.

When they run:

- The preview says which checks the run would run, one line each, just before `nothing was changed`:
  `check <name> | would run <command>`.
- With `--yes`, after everything is written (and also when nothing needed writing), each check runs, in the order of the list,
  and one line says how it went, with what was wanted and what came out:
  `check <name> | passed | wanted status 0, with "<contains>", without "<lacks>" | got status 0 | said <output>`, or the same
  with `failed`. The output is in one line, cut after 300 letters (with ` ...`), and `said nothing` when there is none. A check
  that does not end in a minute is stopped and fails (`got no status: it did not end in 60 seconds and was stopped`);
  `KIOKU_CHECK_DEADLINE`, whole seconds from 1 to 60, lowers that minute. A check that cannot start fails too.
- Then each file of settings that has entries of the package is read back from the disk, and one line says whether each entry
  of the package is where it has to be: `read back | in place | <n> entries of the package in <n> files of settings`, or
  `read back | failed | <file> | lacks <entry>`. It comes after the checks, so it also sees a file that a check changed. A read
  back that fails counts as a check that failed.
- The last line counts them: `checks | passed <n> | failed <n>`. When a check failed, what was installed stays, so that it can
  be mended, and the run ends with status 5, which is not the status of a refusal. A run whose package has no check and no
  settings for the platforms of the run has none of these lines.

What a command of a requirement or of a check writes comes out with its letters as they are: an accented letter is written as
it is, not as `\u{e9}`. Only a control character, a line separator or a change of direction is written as an escape, so that
the output cannot act on the terminal or look like another line. Every other line of the program stays in ASCII, the line
that shows a command included.

Questions or checks that are not right refuse the whole package, as any other fault of the list: `questions` or `checks` that
is not a list; a question without an id of letters, digits and dashes, without its texts, with a default out of its choices,
or with the id of another one; a check without a name, a command or a status; an unknown platform; `{{agent_dir}}` in a check
that is not for one platform; a `fill` that is not true or false.
