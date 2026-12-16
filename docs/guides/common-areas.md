# Common areas

How an area is shared by the drawers under a folder, or by one drawer.

- An area is common to a drawer when the owner marked it for that drawer, it is alive, the drawer is not the one it
  lives in, and neither the drawer nor the area is in the personal or the internal drawer. It is worked out when it
  is read: nothing is copied, and closing or reopening an area, or adding a drawer, writes nothing.
- A mark is by folder (`--folder <path>`, relative to the house or absolute inside it, kept relative and clean) or by
  drawer (`--drawer <drawer>`, by id or alias, kept by id). A folder reaches every drawer whose root is below it,
  also one added later, and no other: `clients` reaches `clients/motos` and not `clients-old/yard`. Only the root of
  a drawer counts, not its extra folders.
- Only the owner marks, takes away and lists the marks (anybody else gets status 1 and the word `owner`). The
  answer to a mark is `common <area> | folder <path> | enters: <drawers>` or `... | drawer <id> | ...`, and to a
  removal `uncommon <area> | ...`; `enters` is where the area is common now, by id, or `none`. With no arguments the
  command writes `common areas: <n>` (or `none`) and a line for each marked area, closed ones too:
  `<area> | <short name> | drawer <drawer of the area> | <marks> | enters: <drawers>`.
- Refused with status 1 and nothing written: a task that does not exist or is not an area, a closed area, an area of
  the personal drawer, the personal drawer as a target, the own drawer of the area, a drawer that does not exist, a
  folder outside the house, the house itself as a folder (use `--drawer`), the same mark twice and taking away a
  mark that is not there (`nothing removed`). A folder badly written, no target or two, no area, two areas or an
  option that does not exist is status 2. The database refuses the same when it is written to without the program,
  and refuses a change to a mark; closing an area keeps its marks, and reading leaves it out.
- `kioku common` is read by every agent, the worker too, for the drawer of the folder or `--drawer <id>`. It writes
  `drawer <id>: common areas: <n>` (or `none`) and a line for each area, by short name and then by id:
  `<area> | <short name> | drawer <drawer of the area> | memories <m>`, where `<m>` is the count of `kioku list
  --areas`: the current memories of the area and of what hangs from it at any level in its drawer, whether the task
  is closed or not. An agent tied to some drawers sees only the areas that live in them, and a drawer it is tied
  away from is answered as a drawer that does not exist, with the words it wrote and no other drawer.
- Where the area is common it comes out in three places, and in each one only the memories that count (the ones that
  were replaced are not there):
  - `kioku brief` of the drawer has one line in the section `areas:`, `  common | <name> | <area> | drawer <drawer of the
    area> | <n> memories | kioku show <area> | kioku search looks in it` (`1 memory` in the singular); with several
    common areas it is still one line, `  common | <name> <area> (<n> memories), ... | kioku show <area> | kioku
    search looks in them`, by name. It names three areas at most, each with at least eight letters of its name
    before the dots (or the whole name when it is shorter): when three do not fit in 160 units it names two or
    one, and the others are counted, `, and <N> more: kioku common --drawer <drawer>`, before the commands at the
    end, which are never cut. An area with no memory that counts is not named. The line takes the place of one
    of the three own areas, so the opening does not grow: with it two own areas come out and `  and <N> more | kioku
    list --areas` counts the others. A drawer with no own area has the section with only that line. The whole house
    (`--all`), the drawer of the area, a drawer it is not common to and an agent tied away from the area do not get it.
  - `kioku search` that starts in a drawer (by folder, with or without `--all`, or with `--drawer`; not outside every
    drawer and not with `--task`) adds, after the memories, their `<n> more` line and the block `connected by the map:`
    and before the jots and the tasks, a block: `from the common area <name>
    (<area>, drawer <drawer of the area>):`, the memories as `#<n> | <type> | <owner> | <day> | drawer <drawer of the
    area> | common | <title>` with their body quoted and without the task they hang from, at most three in all, and
    `<N> more in the common area | kioku show <area>` when all that match come from one area, and `<N> more
    in the common areas | kioku common --drawer <drawer>` when they come from several. The loose memories of the drawer of the area, the jots and the
    personal drawer are not in it, a memory already printed above as a hit is not in it, the limit of the search is
    not spent on it, and a drawer that finds nothing of its own but something common does not say `nothing found`.
  - `kioku save`, loose or with `--task`, is stopped, with status 4 and nothing written, by a current memory of a common
    area that is as alike as one of the drawer is (the same floor): its line ends with `| common area <area> | drawer
    <drawer of the area>`, and `--new <ticket>` saves. Taking the mark away takes the stop away.
