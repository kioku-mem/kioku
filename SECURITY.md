# Security

How to tell the maintainers about a security flaw in Kioku without making it public.

## Report a flaw in private

Do not open an issue, a discussion or a pull request about a security flaw: those are public. Report it through the
private reporting of GitHub: on the page of the repository, open **Security**, then **Report a vulnerability**. Only
the maintainers see the report.

Say in the report:

- the version (`kioku --version`) and the system;
- what the flaw lets somebody do, and to whom;
- the steps that show it, with a house made for the test and no real data.

## What is in scope

Kioku keeps the memory of a house in one database file, and the installer writes in the settings of the AI tools of the
machine. A flaw is, for example, a way to read or change a house that the caller should not reach, a way to make the
installer write outside the files it shows in its plan, or a package of a release that is not the one the tag built.

Whoever launches `kioku` or `kioku-mcp` already rules on that machine: picking another house, another caller or another
program is not a flaw.
