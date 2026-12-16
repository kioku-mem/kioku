# Drawers

What a drawer is, how it gets its names and folders, and how the drawer of a folder is found.

- A drawer has an id, a long name of 1 to 200 letters (the id until it is named), a path, aliases and a description.
  Only the owner changes the list of drawers, their names, their aliases and their folders.
- `kioku admin drawer name <drawer> <long name> [--alias <alias>]` answers `named <id> | <long name>` and, with an
  alias, ends in ` | alias <alias>`. Naming again keeps the aliases. A blank name or one of more than 200 letters is
  badly written (status 2); an alias that is badly written is too, and then the name does not change either. An
  alias that is the id or an alias of another drawer is refused (status 1) and the message names that drawer. The
  alias works wherever a drawer is asked for, also for an agent tied to that drawer. The personal drawer is not named
  and takes no alias; the database refuses an alias for it too.
- A drawer may have folders besides its root. `kioku admin drawer folder add <drawer> <path>` answers
  `added folder <path> | drawer <id>`, with the path kept relative to the house and clean; the path is given absolute
  or relative to the house. `remove` answers `removed folder <path> | drawer <id>` and `list` writes one line
  `<path> | drawer <id>` for each folder, or `no extra folders`. From an extra folder, or from a folder inside it,
  every command that finds its drawer from where it runs works in that drawer, as from its root.
- **The drawer of a folder.** A command that finds its drawer from where it runs looks at the folder where it runs and
  at each folder above it, up to the root of the nearest repository, which is looked at too; the search goes no higher.
  The drawer is the one whose root or extra folder is the first that the search meets, so when two drawers hold the
  folder the deepest wins. The root of the house is never looked at in this search, whether it is the root of a
  repository or not. When the search finds no drawer, the folder that stands for the caller is the root of its
  repository (the folder itself when there is no repository) and the drawer is found by that exact path. So the root
  of the house, and a project with no drawer of its own, fall in `home`; a folder of the house that no drawer holds
  has no drawer (`no drawer here`); and a repository that was not added as a drawer has none either, also when it is
  inside the folder of a drawer. Two examples. One repository holds the whole house and the drawers `web` and `api`
  were added for `apps/web` and `apps/api`: from `apps/web/src` the drawer is `web`, and from `libs/pagos` it is
  `home`. A house with no git and a drawer for `clients/acme`: from `clients/acme/invoices` the drawer is the one of
  `clients/acme`, and from its sibling `clients/other` there is none. The commit of a memory is still the head of the
  repository where the caller stands. The commands of the terminal, the hooks and the server for assistants all use
  this rule.
- A folder is refused (status 1, nothing written) when it is outside the house, belongs to a drawer already, is the
  root of another drawer or the root of the house (the message names that drawer, `home` for the house), is inside a
  repository whose root is another folder (the message names the root), or is asked for the personal drawer. A path
  with `..`, a doubled or a trailing `/`, or an empty path is badly written (status 2). Taking away a folder that is
  not one of that drawer is refused and names the drawer. A new drawer cannot have as its root a folder of another.
  The database refuses all of this too.
- `kioku list --drawers` writes `drawers: <n> | alive work of the first level` and, for each drawer, a line
  `drawer <id> | <path> | <long name>`, with ` | aliases a, b` when it has them and `-` as the path of the personal
  drawer, and under it, indented by two spaces, its open, active and parked tasks that have no parent, in the form of
  `kioku list`. Five tasks at most for each drawer, then `and <n> more | kioku list --drawer <id>`. The order is the
  house, the drawers of a repository by id and the personal one last; the personal drawer comes without tasks and the
  internal one never comes. An agent tied to some drawers sees only those. The option goes alone: with `--drawer`,
  `--all` or any other option it is badly written, and so it is without `KIOKU_AGENT`.
- `kioku describe [--drawer <id>] [<text>]` takes the drawer from `--drawer` or from the folder. With a text it
  writes the description in place of the one before and answers `described <id> | lines <n>`: the text is one
  argument (or `-`, read from the input) of three lines at most, each of 120 letters at most counted as letters and
  not as bytes; more is refused (status 1) and the message says the limit, and a blank text is badly written. Without
  text it answers `drawer <id> | described by <agent> | <day>` and every line quoted with `> ` and escaped, or
  `drawer <id> | not described` and the way to write one. Only the description changes: not the name, the path or the
  aliases. A worker reads and never writes (the message names `kioku jot`); the personal drawer is written by the owner
  and the agents allowed in it and read by everybody; an agent tied to some drawers describes and reads only those.
  The database refuses a description of more than three lines or with a longer line.
