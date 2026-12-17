# The map

The things a memory talks about, the cables between them, and how `kioku wire` writes them.

The map says which things the memories talk about: a machine, a program, a person, a company. A thing has a name, a kind
and a drawer, and it can have other names (aliases). `kioku wire <number>` and `kioku save --thing` write it; both ask
for `KIOKU_AGENT`, and a worker does not write it (it leaves a `kioku jot`).

- A memory names a thing in two ways: by a mention, said with `--thing` or held by a cable, which is stored; or by its
  text, which is worked out when it is read and never stored. The text names a live thing that the reader sees in the
  drawer of the memory or in `home` when its title or its body holds the name or an alias of the thing, of 4 letters or
  more, as whole words of the plain form (what is right before and after is not a letter or a digit), and no other live
  thing of those two drawers has that same form. A corrected name or a new alias reaches every memory at once.
  `save` and `supersede` (the line below), `search` (its `names:` line and `connected by the map:`) and `kioku thing`
  read both ways with this one rule, each thing once; what the reader does not see is neither named nor counted.
- After a memory is saved, `save` and `supersede` say what it names in the line `names: <name> (<kind or no kind>), ...`:
  what `--thing` said and then what the text names, in the order it comes, each thing once. With none, the line says
  where it looked: `names: none of its words is a thing of <drawer> or of <home>` (one drawer when both are the same).
  Only `--thing` writes a mention; the text writes none and makes no thing. A name that several things share is not
  counted, and is said in one more line, `not counted, a name that several things share: <name> (<kind> in <drawer>,
  ...); pick one with: kioku wire <number> --thing "<name>:<kind>" or --thing "<name>@<drawer>"`. When a step fails the
  memory stays saved and a `note:` line says why, as for `--thing`.

- `--thing <name>[:<kind>]` names a thing. The name is read without capitals, accents or quotes, so `Pottery Kiln`
  and `pottery kiln` are the same name. The kind is the word after the last `:` when it is one of the kinds of the list; a
  kind that is not in the list is badly written (status 2) and the answer prints the list. A name has at most 200 letters.
  The spaces at the edges of the whole text, of the name, of the kind and of the drawer do not count: `" Kiln : machine "`
  is the thing `Kiln` of kind `machine`. The letters are counted without them, and a line break or a tab, even at the edge, is
  badly written.
- Where a thing is looked for, in this order: the drawer of the memory; `home`, when the caller sees it; the other drawers
  that the caller sees. The first place that has it gives it. Several things in the last place, or the same alias on two
  things, are refused with the things named: say the kind (`<name>:<kind>`), or the drawer.
- `<name>@<drawer>` looks only in that drawer and never makes a thing there. A drawer that does not exist and one that the
  caller does not see get the same answer, which lists the drawers that the caller sees.
- An order is done in three steps, in one transaction, so that the place of an option in the line does not change what it
  does: first the `--thing` that come with a kind and whose name is not the name of an `--alias` of the order, in the order
  written; then the `--alias`, in passes (an alias whose thing is not found yet waits when that thing is the name of another
  alias of the order that is not given yet; two aliases that name each other are refused); then the other `--thing`, in the
  order written. An alias that the order gives serves for a `--thing` with a kind, one with `@`, for adopting and for a name
  that a thing of another drawer has. What an order does is what the same statements do in two orders one after the other.
- A thing that does not exist is made in the drawer of the memory when the name comes with a kind; `wire` asks for the
  kind otherwise, and `save --thing` makes it with no kind. A thing with no kind that is named with a kind gets that kind
  (`adopted`) unless a merged thing keeps that name and kind (refused, with the thing that stays) or a live thing of the
  drawer already has the name of the thing and that kind (refused, with that thing: if they are the same, the owner merges
  them); only the live things with no kind count for that, and among them the name rules over an alias. A thing that has a
  kind never changes it. `--here` (only in `wire`) makes the thing in the drawer of the
  memory even when a thing of that name is in `home`, and it asks for a kind.
- A thing that the order would make, with a kind, and that looks like one that already exists stops the order: `wire`
  exits with code 4, prints on its normal output what it found and writes nothing (`nothing is written`: no thing, alias,
  cable or mention of the order stays, not even the ones that were fine). It looks in the drawer of the memory and in
  `home` when the caller sees it, never in another drawer and never at what is personal when the caller does not see it. A
  thing looks like another when their plain names (the form of the name without capitals, accents or quotes) share
  trigrams, the groups of three letters that a word has, with its edges padded, at the rate that Postgres `pg_trgm` calls
  `similarity`: 0.45 or more, counted with whole numbers (`common * 20 >= union * 9`), stops the order. The same name with
  another kind looks like it too, and so does an alias of a thing. What the same order makes or gives does not count, and
  neither does a thing that exists and is only used, adopted or joined by a cable, an alias, `save --thing` or a
  `--thing` with no kind. With `--here` the thing of `home` with the same name is left out, because the order asked to
  make it here. The answer is, for each thing that would be made, in the order written:

  ```text
  stopped before wiring #41 | these new things look like others that exist
    new Clay Furnace | machine | drawer app
      like Pottery Kiln | machine | drawer app
      like Pottery Kilns | machine | drawer app
      and 2 more
  if it is one of those, name it with its kind: --thing "<name>:<kind>"
  if the memory calls one of those by another name, give it as an alias: --alias "<the name the memory uses> = <name>:<kind>"
  if it is another thing, repeat the same command with --new
  ```

  Up to five `like` lines come, the most alike first (then by plain name and by age) and `and <k> more` for the rest; a
  `like` line is the stored name of the thing, its kind and its drawer, an alias counts with the name of its thing. `--new`
  repeats the order and makes the thing; it is bad use (status 2, nothing written) when the order would not have stopped.
  When the order fails for another reason (status 1) it says that failure first, and under it the new things that look
  like others, unless `--new` was given. The refusals of the caller and of the memory are the same with or without `--new`.
  The order takes the turn to write before it looks, so two orders at once never both make a thing that looks like the other.
- `--alias "<other name> = <thing>"` gives the thing another name, in the name of the caller and from the memory. The thing
  must exist: `--alias` never makes it and never gives it a kind. An alias that names with a kind a thing that has none is
  refused (`no kind`) with the ways forward: name it without a kind, give it the kind with `--thing` (that counts in the same
  order), or say the one of another drawer with `@`; the thing with no kind of the drawer is not jumped over to reach one of
  `home`. The name is refused when another live thing has it as its name or as an alias in
  the drawer of the thing, in the drawer of the memory or in `home` (when the caller sees it), whichever memory gave that
  alias, except an alias that a personal memory gave when this memory is not personal; the refusal names the other thing and
  not the memory that gave the alias. An alias that the thing has already, whoever gave it, is `already there`. A personal
  memory gives an alias only to a personal thing: when the thing is found outside what is personal, one thing or several, the
  order is refused with that rule and nothing of outside is named. `--alias` alone records no mention.
- `--cable "<from> | <cable kind> | <to> | <state> | <phrase>[ | <second phrase>]"` joins two things. Each side is looked
  for like a thing named with `--thing` and is never made by the cable: a thing that does not exist comes in a `--thing` of
  the same order. The kind is one of the cable kinds and the state is `done` (the memory says it exists or happens),
  `decided` (the owner decided it and it is not done yet) or `trial` (it is being tried); `kioku wire` without a number
  lists them with what each one means. The phrase is copied as it is from the title or the text of the memory, and it
  may hold a bar. Each side has to be named in the phrase as a whole word, by its name or by an alias; when the phrase
  names only one side, a second phrase (also copied as it is, and looked at on its own) names the other. A phrase has at
  most 2000 letters. A cable is said in the name of the caller, with the day of the memory.
- Saying a cable that the memory already has (the same union, state, memory and agent) writes nothing and its line says
  `already there`; another state or another agent is a new cable, and under a cable the answer shows the same union alive
  in another state (`    other state <state> | <day> | #<memory> | declared by <agent>`) when the caller sees where it is.
  Saying again adds to what the memory already said and never replaces it.
- `--retire "<from> | <cable kind> | <to>"` retires the live cables of this memory with that union, of any state and by
  whoever said them; with no phrase it never touches a cable of another memory, of a paper, of another kind or
  the other way round. When there is no live cable to retire it is refused (status 1). In one order the retirements go
  before the new cables, so retiring and saying the same union writes the new cable.
- `--retire "<from> | <cable kind> | <to> | <phrase>[ | <second phrase>]"` is how a memory denies a cable that another
  memory said: with a phrase of its own, copied as it is from its title or its text, that names both sides like the phrase
  of a cable (a second phrase may name the other side). It retires the live cables of that union, of any state, that any
  memory said (current or superseded) and that the caller may write, in the same world as the memory of the order: a
  memory that is not personal retires no cable of a personal memory and a personal one retires none of another, and an agent
  tied to some drawers retires only cables of memories of its drawers. Each retired cable keeps the memory that denies it
  and the phrase, and a cable of a `paper` is retired by no order, only by the owner (`kioku admin`). It takes no state: a
  fourth part that is exactly `done`, `decided` or `trial` is badly written (status 2), and so is an empty one; a phrase
  longer than 2000 letters is too, once the memory exists and the phrase is in it. When the union has nothing that a
  memory can retire the order is refused (status 1), and says that a cable of a paper is retired by the owner only when
  the union has one. A retirement with a phrase wins over one with none of the same union, whatever their order. The
  answer has a line `  retired <from> | <cable kind> | <to> | <state> | <day> | declared by <agent> | from #<memory>`
  with the memory of the cable, and the mention that a cable held is retired in the memory of that cable, when no other
  live cable of it touches the thing and it was not said by hand (`  mention retired <thing> | #<memory>` when that memory
  is not the one of the order).
- The two sides of a cable are things that the memory talks about: each gets a mention that the cable holds. A mention
  that is alive keeps who said it. Saying a thing with `--thing` that a cable holds makes that mention said by hand, and
  it comes back if it was retired. Retiring a cable retires the mentions that only it held, and the answer has a line
  `  mention retired <thing>` for each; a mention said by hand is never retired.
- `kioku wire` without a number shows the use, how to write a cable, what to be careful with and the lists of cable
  kinds, states and thing kinds, each with its meaning and an example; the lists are the ones that the database checks.
- The answer of `wire` is `wired #<number> | things <t> | cables <c> | retired <r> | aliases <a>`, a line `  thing
  <name> | new|used|adopted | <kind or no kind>` for each thing, once, in the place of its first appearance (a thing
  that is named twice says what the order did to it: `new` if the order made it, `adopted` if it gave it its kind,
  `used` if not; the kind is the one it has when the order ends; its drawer is said when it is not the one of the
  memory, and the alias by which its first appearance found it only when the order neither made it nor adopted it) and a
  line `  alias <other name> | <thing>` for each alias, with `| already there` when the thing had it. For each retired
  cable it has a line `  retired <from> | <cable kind> | <to> | <state> | <day> | declared by <agent>` and for each
  cable `  cable <from> | <cable kind> | <to> | <state> | <day>`, with `| already there` when it was. All of an order is
  written or none: what is refused (status 1) or badly written (status 2) leaves nothing written. A memory that is not
  seen, that does not exist or that is in the internal drawer gets the same answer.
- `save --thing` saves the memory as always and then notes its things with the same rules; its answer is the same line.
  A thing that is badly written stops before the memory is saved (status 2). What fails when the thing is looked for
  leaves the memory saved, status 0, and a line that starts with `note:` says that the memory is saved, why the things
  were not noted and `kioku wire <number> --thing "<name>:<kind>"`; none of the things of that order is noted.
- The database keeps the names: a drawer does not hold two things with the same name and kind, and an alias is not the name
  or an alias of another thing of its drawer or of `home`.
