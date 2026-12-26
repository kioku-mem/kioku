# Health

How to know whether the memory works, from one line to the check of the whole file.

`kioku health` answers in one line. It counts what the caller sees, then writes a probe memory, looks for it by its
words and undoes it all in a transaction that is never committed, so no row, event or number is left.

- `kioku ok | memories <all> | current <current> | jots <unverified>` with status 0.
- A worker only reads, and that is not a failure: `kioku ok | read only | memories ... | current ... | jots ...`.
- `kioku fails | write | <cause>` or `kioku fails | search | <cause>` with status 1; for example when another writer
  holds the turn for longer than the wait. A caller the house does not know gives `kioku fails | agent | <cause>`.
- `kioku unreachable | <cause> | <way>` with status 3 when there is no house or the file is not a database or is damaged.
  The cause is the one of before and may carry ` | ` itself when it names a path, so read the line by its first part and
  its last. The last part is always the same text: it says to look at `KIOKU_HOME` and, if that does not help, to tell
  the owner of the house. `kioku brief` says the same line through the same function, and nothing is written.

## The check of the whole file

When a command opens the database it checks that the file is a Kioku database (the `application_id` of the file), the
file and its folder (a plain file, no link, one hard link, a local disk) and the settings of the connection, and it turns
on `cell_size_check`. Those run on every command. What does not run on every command is the quick check of SQLite
(`PRAGMA quick_check`) over the whole file, which costs time in proportion to the size of the database.

- The quick check runs when there is no record of one that passed, or when the last one that passed is more than 10
  minutes old. When the record is there and is not older, the command does not run it. The 10 minutes are one constant
  of the program: no option and no environment variable changes it.
- The record is the file `.kioku/last-check` of the house: one line, `kioku-check 1 <seconds> <disk> <number> <born>
  <house>`, where `<seconds>` is the time the check passed (seconds since 1970, UTC) and the rest says which database
  file it was: the disk and the number of the file, when the system says when it was born (`-` when it does not) and
  the id of the house written in the database. It is written only after a check passes, in a temporary file that is then
  renamed over the record, so it is never half written and two commands at once cannot break it. It is private
  (permission 600, or less when the database has less).
- It does not count, and the check runs, when the record is missing; is a link, a folder, or a file with more than one
  hard link; is more open than the database file; cannot be read; has another form (anything but that one line, ended by
  a line break); is dated after the moment the command runs; or speaks of another database file: a file that replaced the
  database, a copy moved over it, or the database of another house written into it. What it does not recognise is a copy
  of the same house written over the same file in place (the same disk and number, and the same id of the house): that
  database is believed for the rest of the 10 minutes.
- A damage that comes inside the 10 minutes is found when the record is older than that, or when `kioku admin doctor` runs.
- A record that cannot be written is not a failure: the command answers and the next one checks again.
- A check that fails says `the database file failed its health check; restore it from a copy`, with
  status 3, leaves no record and takes the old record away, so every later command checks and fails the same.
- `kioku admin doctor` also compares the index of each state of the memories with the memories in that state:
  `memory_index_check ok`, or the name of the index that does not agree and why. `kioku admin search tokenizer` with the
  splitter in use builds them again.
- `kioku admin doctor` always runs the check, whatever the record says, and so does every command that has a migration
  to run when it opens the database. A check that passes there leaves a record like any other.
- On Windows there is no record, and every command runs the quick check. Windows gives no disk and no number of a file
  to a program in stable Rust, and the birth time alone can pass to a file that is moved over the database.
- On Windows a database on a share of a server (a path that begins with `\\server\share`) is refused like one on a network
  file system: `the database is on a network share; move the house to a local disk`.
