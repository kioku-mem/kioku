# Merging and moving things

How two things of the map become one, and how a thing moves to another drawer.

Two commands of the owner change the map: `kioku admin thing merge <name> --into <name>` and
`kioku admin thing move <name> --from <drawer> --to <drawer>`. Only the owner uses them: whoever calls with no
`KIOKU_AGENT`, or as the owner, goes on; every other registered agent gets `only the owner can do this; ask the owner`
whatever it wrote after, and an agent that is not registered is told so. A line that is badly written (a missing or repeated
`--into`, `--from` or `--to`, an option of the other command, a word too many or too few, a kind that is not in the list, a
name that is empty or has more than 200 letters or a control character) is status 2 and is said before the house is opened
and before it is asked who calls. Neither command writes an event, a memory or a task, and nothing is deleted: no thing, no
cable, no mention and no alias.

```console
$ kioku admin thing merge "Old Gate:machine" --into "Front Gate"
merged Old Gate | machine | drawer yard | into Front Gate | machine | drawer app | cables 8 | retired 5 | mentions 3 | aliases 4
  retired | to itself 2 | repeated 3
  mentions left in the merged thing: 6
$ kioku admin thing move "Pottery Kiln" --from app --to home
moved Pottery Kiln | machine | from app to home | aliases 2 | cables 3 | mentions 2
```

- A name is `<name>:<kind>` as everywhere in the map. `merge` also reads `@<drawer>` (an id or an alias of a drawer) at the end
  of each name; with no drawer it looks in every drawer except `personal` and `system`, and what is personal is named with
  `@personal`. `move` reads an at sign as part of the name: the drawer goes in `--from`. A thing is found by its name or by
  an alias, and the name rules over the alias. A name that is only the name of a thing that was merged does not lead to the
  one that stayed: it is refused saying which one stayed (`was merged into`), because neither command can be undone.
- `merge` marks the thing that goes as merged, by the owner, with the hour of the database, and every thing that was merged
  into it follows the one that stays. The cables with the thing that goes at an end, live or retired, pass to the other thing;
  the live ones that would join the thing with itself are retired where they are, and the live ones that would repeat a live
  cable of the other thing (the same ends, kind, state, memory or paper, and agent) are retired and pass. The mentions pass
  unless the other thing has the memory already: then the mention of the other thing comes back if it was retired, or
  becomes one said by hand when the one that goes was said by hand, and no mention is retired. The aliases pass, except
  the ones the other thing has and the ones called as either name, and the name of the thing that goes stays as an alias of
  the other, with no memory and in the name of the owner. Nothing about the kind, the name or the fixed mark of either thing
  changes, and the two things may be in two drawers and of two kinds. The answer is one line, and the lines `retired` and
  `mentions left in the merged thing` only when their number is not zero. If the database refuses any step, nothing is
  written and the answer says `nothing was merged: the database refused it`.
- `merge` refuses a thing that is not there (`no thing`), the same thing named twice, a drawer that does not exist or is
  `system` (`unknown drawer`, with the drawers that can be named, never `personal` or `system`), a thing that was merged
  and a thing that is personal and is merged with another thing of another drawer: what is personal does not cross. Several
  things behind one name are refused with one line each that can be typed as an argument (`<name>:<kind>@<drawer>`); a
  thing with no kind that shares its drawer and its name with one that has a kind has no such line and is asked for by
  an alias of its own.
- `move` writes one row that says who moved the thing, from which drawer to which and when, and the database changes the
  drawer. Its aliases, cables, mentions and memories do not change, and what was merged into it stays in its drawer. The
  answer counts all the aliases, cables and mentions of the thing, live or retired. The drawers are looked at in this order:
  that both exist, that neither is personal, that they are not the same, and then the thing in the drawer it leaves. It
  refuses a destination that already has a thing with the same name and kind (also one that was merged), and a destination
  where a thing with a kind and one with no kind would be side by side: the one moved has a kind and a live thing with no
  kind has its name there, or the other way round (`with a kind`, `without a kind`). Two things with a kind and the same
  name live side by side. If the database refuses the row, nothing is written and the answer says
  `nothing was moved: the database refused it`.
- `kioku admin relocate` moves tasks and does not touch the map.
