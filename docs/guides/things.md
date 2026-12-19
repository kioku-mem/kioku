# Seeing a thing

How `kioku thing` shows one thing of the map with its cables and the memories that name it.

`kioku thing <name>[:<kind>] [--drawer <id> | --all] [--all-cables]` shows one thing and only reads: it writes no row and no event, and it
asks for `KIOKU_AGENT` as `search` does. An agent, the owner and a `worker` are all let in, and a `worker` sees the same as
an agent, byte for byte.

```console
$ kioku thing "pottery kiln"
thing Pottery Kiln | machine | drawer app | fixed
aliases: Clay Furnace, The Big Oven
cables (2):
  uses Pottery Kiln:
    Dock Crane (machine) | done | 2026-03-02 | #41 (and 1 more origin)
  Pottery Kiln produces:
    Glaze Batch (data) | decided | 2026-02-11 | paper plan.md
retired cables: 1; kioku thing 'Pottery Kiln:machine' --drawer app --all-cables shows them
memories (7; newest 5):
  #41 | 2026-03-02 | drawer app | Kiln schedule
  #38 | 2026-02-20 | drawer app | Glaze tests
  #30 | 2026-02-11 | drawer yard | Dock gear | superseded
```

- The name is read as `wire` reads it: without capitals, accents, quotes or spare spaces, and `<name>:<kind>` narrows the
  search to that kind. A thing is found by its name or by an alias, and when some thing is called so, only the things that
  are called so count: the name rules over the alias. A thing that was merged into another does not count. A name with an
  at sign is a name, not a drawer: the drawer is chosen with `--drawer` or `--all`.
- Where it looks: with no option, the drawer of the folder and then `home`; with `--drawer <id>` (an id or an alias of a
  drawer), that drawer and then `home`; with `--all`, every drawer the caller sees at once. The thing of the drawer wins
  over the one of `home`, and a thing of `home` is shown from any drawer. Outside every drawer, with no option, the order is
  refused. `--drawer` and `--all` together, no name, two names, a kind that is empty or not in the list, a control character
  and a name of more than 200 letters are badly written (status 2).
- The first line is `thing <name> | <kind or no kind> | drawer <id>`, with ` | fixed` at the end when the owner fixed it.
  The name is the one stored, not what was typed or the alias that found it. A line `aliases:` follows when the thing has
  aliases the caller sees, by their plain form. Then `memories: none`, or `memories (<n>):` (`memories (<n>; newest 5):`
  when there are more than five), which counts the memories that name the thing, by a mention or by their text, each
  once (see The map), with a line for each of the newest five: number, day, drawer and title, and `| superseded` or
  `| archived` when the memory no longer counts. A mention that was retired does not count, and one that entered by a
  cable counts like any other. What a person wrote comes with its control characters escaped.
- The cables of the thing come between the aliases and the memories: `cables: none`, or `cables (<n>):` with one header
  for each kind and way (`<kind> <thing>:` when the cable goes to the thing, `<thing> <kind>:` when it leaves from it)
  and under it one line for each union, state and way of ending: `<other thing> (<kind or no kind>) | <state> | <day> |
  <origin>`. The origin is `#<memory>` (with `(superseded)` or `(archived)` when that memory no longer counts) or
  `paper <path>`; the newest cable of the union gives the line and `(and <k> more origins)` counts the rest, a paper
  being one more origin. A union written the other way round, or in another state, is another line. A cable shows only
  when the caller sees both things and, for a cable of a memory, that memory, by the same rule as everything else, and
  every count is of what the caller sees. The lines go first for the things of kind `flow`, `paper`, `channel`,
  `person` and `agent`, then the rest, then `program` and `data`; inside, the union with the newest cable first.
  Every live line shows, up to 300: with more, the header says `cables (<n>; first 300 shown):` and a last line says how
  many more cables there are and gives the order that shows them all (`kioku thing '<name>' --drawer <id>
  --all-cables`), written to be typed as it is. The retired cables do not show: a line `retired cables: <n>; <order>
  shows them` counts them. With `--all-cables` all the cables show, with no limit, the header is `cables (<l> live, <r>
  retired):` when some were retired, and each retired line ends in `| retired <day> by <agent>` and, when a memory that
  denies it retired it (`wire --retire` with a phrase) and the caller sees that memory, in `from #<memory>`. The option
  goes anywhere among the options and changes nothing else.
- A thing that is not there is refused (status 1) with its name and where it looked; when it is in other drawers the
  caller sees, the answer says which and how to ask with `--drawer`. When it is not there anywhere the caller looks, the
  answer goes on with `similar things, the nearest first:` and one line for each thing that looks like the name, `
  <name> | <kind or no kind> | drawer <id>` (five at most, then `  and <k> more`). A thing looks like the name from 0.20
  up, counted with whole numbers (`common * 5 >= union`) on the plain names and on the aliases the caller sees, in the
  drawer that was looked at and in `home`, or in every drawer the caller sees with `--all` (never the personal one
  unless it was asked for). When nothing looks like it the line is `none looks like it; look in every drawer with
  --all`, and with `--all` just `none looks like it`. When the name exists in another drawer the caller sees, that is
  said instead and no list comes. A thing that the caller cannot see is never named. Several things that answer to the
  name are refused with how many there are, in which drawer, and one line for each that starts with two spaces and
  `kioku thing ` and can be typed as it is, from any folder: with `--drawer` or `--all` each line carries its drawer.
  When their kinds differ the answer asks for the kind and each line is `<name>:<kind>`; when they have the same kind it
  does not.
- The personal drawer is looked at only with `--drawer personal`, by the owner and the agents allowed in it: `--all` never brings it, no refusal
  names it and no list of drawers has it. A personal memory or alias never shows on a thing that is not personal, even
  when the personal drawer was asked for. An agent tied to some drawers sees only those: what is in another drawer is for
  it a thing that does not exist, and a drawer it does not see is answered as a drawer that does not exist. Every count is
  of what the caller sees.
