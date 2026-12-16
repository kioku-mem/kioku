# A first session

Open a house, save a memory, find it again, and run a task from open to closed, in the terminal.

Every output below is what the program printed, with the home folder shown as `/srv/user`. The task id is made up when
the task is opened, so yours will be another one.

## Open a house

A house is a folder that holds a `.kioku` folder with one database file. `KIOKU_HOME` says which folder it is, and
`kioku admin init` opens it with the name of its owner:

```sh
export KIOKU_HOME="$HOME/memory"
mkdir -p "$KIOKU_HOME"
kioku admin init --owner ana
```

```text
opened a house in /srv/user/memory | owner ana
```

The caller comes from `KIOKU_AGENT`. Here the caller is the owner:

```sh
export KIOKU_AGENT=ana
```

## Save a memory and find it

A memory is saved into a drawer with its kind, a title and a body. A new house has the drawer `home`:

```sh
kioku save --drawer home --kind decision "Backups run at night" "The backup of the shop runs every night at two, when nobody works."
```

```text
saved #1 | drawer home | loose | kind decision
names: none of its words is a thing of home
```

`kioku search` finds it by its words, and `kioku show` shows it whole:

```sh
kioku search backup
kioku show 1
```

```text
search for "backup" in every drawer except personal and system
#1 | decision | yours | 2026-12-16 | drawer home | Backups run at night
> The backup of the shop runs every night at two, when nobody works.
memory #1
state: current
kind: decision
drawer: home
owner: yours
saved: 2026-12-16T08:35:53.447Z
title: Backups run at night
body:
> The backup of the shop runs every night at two, when nobody works.
```

## Run a task

A task is opened with the reason it exists, taken by the one who works on it, and closed with its proof. Here the proof
is a memory saved into the task:

```sh
kioku open --drawer home --why "A backup that was never restored is not known to work" "Test a restore of the backup"
kioku take home-uiyj
kioku save --task home-uiyj --kind lesson "The restore of the backup works" "Last night's backup was restored into a scratch folder and every file opened."
kioku close home-uiyj --done --proof 2 --reason "The restore works"
```

```text
opened home-uiyj | drawer home | open
taken home-uiyj: Test a restore of the backup
saved #2 | drawer home | task home-uiyj | kind lesson
names: none of its words is a thing of home
closed home-uiyj (done)
```

## Ask whether the memory works

```sh
kioku health
```

```text
kioku ok | memories 2 | current 2 | jots 0
```

## Next

- [Connect the AI tools](../guides/connect-tools.md), so that an agent reads and writes the memory by itself.
- [Tasks](../concepts/tasks.md) and [Searching](../guides/search.md) say every step and every answer.
- [Commands at a glance](../reference/summary.md) lists every command.
