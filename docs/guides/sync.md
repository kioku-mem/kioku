# Crossing the memory between machines

How `kioku sync` keeps the memory of several machines of one owner together, with no server between them.

Each machine has a house of its own, whole and usable without a network. The house of a machine is a **node**, and any
two nodes can cross what they learned. What a node receives it also hands on: when the first machine crosses with the
second one and the second one with the third, the third one gets what the first one knew.

## Start

1. Put the same version of `kioku` on each machine.
2. Open a house on each one with the same owner: `kioku admin init --owner <name>`. Houses of different owners do not
   cross.
3. From one of them, cross with the other: `KIOKU_AGENT=<owner> kioku sync peer node-b`.

A house that began as a **copy of the folder** of another one has the same id of node, and a crossing between the two is
refused. Run `kioku sync new-node` once in the copy. What both already had is known as the same and does not come twice.

Only the owner, and an agent that may use the personal drawer and is not tied to some drawers, may run `kioku sync`: a
package has **every drawer, the personal one too**.

## Cross with one command

```sh
kioku sync peer node-b
```

It brings what the other node learned since the last time and then sends what the other one lacks. It runs `ssh` with
the remote and one line to run there (`kioku sync export`, then `kioku sync import`), so the names, keys and ports are
the ones of the settings of ssh. A machine that does not answer in 15 seconds, or that stops answering, ends the command;
`--transport ssh` calls it with no option.

- `--program <command>` says how kioku is called there. A shell opened by ssh for one command often lacks the variables
  and the `PATH` of a session, so it is common to need
  `--program 'KIOKU_HOME=/srv/house KIOKU_AGENT=pat /usr/local/bin/kioku'`.
- `--transport <command>` is called in the place of `ssh`, in the same way: its own words, then the remote, then one
  line that a shell has to run in the other machine. `--transport 'ssh -p 2222'` adds options to ssh.

Each half is whole on its own. When the second one fails, what came stays here, and the same command again goes on from
there. The command does not repeat itself: whoever wants a crossing every hour puts it in the timer of the system.

## Cross with a file

```sh
kioku sync export --out memory.jsonl          # in one node
kioku sync import --in memory.jsonl           # in the other one
```

Without `--out` the package goes to the standard output, and without `--in` it comes from the standard input. The file
is new and only its owner reads it; a file that exists is not written over. **The package is not encrypted**: it is the
whole memory as text, so it travels by a channel that is private and is deleted after.

`export` says a cursor. `export --since <cursor>` writes only what came after it. A cursor that is not of this node, as
after the house was put back from an old copy, gives everything. A package that starts after what the other node has
received is refused, because what is between them would be lost; the refusal says which cursor to use.

An import is one transaction: a package comes in whole or not at all. One that is cut, damaged or of another format is
refused and writes nothing, and so is one with a row under a key that is not its own, or signed by an agent that is a
worker in this house and did more than leave a jot. Bringing the same package twice changes nothing the second time.

## When two nodes changed the same thing

Nothing is written over in silence. `kioku sync status` lists the open disputes, with both sides and the command that
decides each one:

- **A memory that was replaced in two nodes**: both new memories stay current. Replace the two with one,
  `kioku supersede <number> --merge <number> --reason <why> <title> <body>`, or leave them as they are with
  `kioku sync settle <dispute>`.
- **A part of a task** (its texts, its state, its mark of stuck, where it hangs or what goes before it), the paper of a
  memory or the review of a jot: the newest change counts in every node, and the other one is kept and shown. Changing
  that part again closes the dispute, and so does `kioku sync settle`, which leaves it as it is.
- **Two tasks hung from each other, or put one after the other**: the newest change gives way, so no circle is left.
- **A task hung from another one that was relocated meanwhile**: it stays in its drawer, at the first level.

Changes in different parts of one task are not a dispute. A dispute that is decided in one node closes in the others in
the next crossing. The newest change is told by the clock of each machine, so keep the clocks right; a change made after
seeing another one always wins over it, whatever the clocks say.

## What crosses and what does not

| Crosses | Stays in each machine |
|---|---|
| Memories, with their replacements, links and disputes | The map: things, cables, and which things a memory names |
| Tasks, with their steps, notes, order and history | Which drawers share a common area |
| Jots | The notes of a session |
| Drawers and agents that the other node lacks | The permission of an agent in the personal drawer |
| The paper of a memory | The record of a relocation, so it is undone where it was made |

- An import archives the memories of kind `task` of every task that is closed after it, by the rule that closing a task
  follows. The jots that a closing discarded cross as reviewed; a jot of the other node that the closing did not see stays
  unverified until `kioku admin archive-closed --apply`.
- A memory keeps its number and a task its id when they are free in the other node. When they are taken, the one that
  arrives gets another, and the import says how many. What the memory joins follows it, but a number written inside a
  text (`#12`) stays as it was written.
- A drawer is known by its id or another name; the home and the personal ones are the same in every node. The import
  says the drawers it makes; a drawer made this way has the folder it had in the other node.
- A new agent arrives without the permission in the personal drawer, whatever it had in the other node: the owner gives
  it with `kioku admin agent allow <name> --personal`.
- The last note of a task is the last one that arrived in that node; the history of the task goes by the hours.
