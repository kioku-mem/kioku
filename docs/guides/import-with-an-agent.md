# Import memories from another tool

Bring existing memories from Engram, claude-mem, MCP Memory, or any other memory tool into Kioku with a dry-run preview first, original timestamps preserved, and zero silent truncation.

This guide works both for a person running `kioku import` directly and for an AI agent asked to migrate memories from another tool.

## The rules

These hold at every step.

- **Preview first, write only after a yes.** Run `kioku import <file>` without `--yes` first and show the entire summary before writing anything.
- **Never read or print keys, tokens, or `.env` files.** If the old memory lives in a cloud service (such as Mem0 or Supermemory), ask the person to export the file themselves instead of reading credentials.
- **Never delete, disable, or modify the old memory.** `kioku import` only reads an exported file and leaves the old tool untouched until the person chooses to remove it.
- **Never invent dates or drop details.** Keep original timestamps in UTC when the export has them; leave `created_at` absent when it does not. Never shorten or summarize a memory body.
- **Drawers are created by the person.** `kioku import` never creates drawers on its own.

## Built-in formats

`kioku import` reads three external export formats directly and auto-detects the format from the file (you can also pass `--from engram|claude-mem|mcp-memory|kioku`).

### Engram

Export from Engram (versions `0.1.0` and `0.2.0` are supported):

```sh
engram export --all engram-export.json
kioku import engram-export.json
```

### claude-mem

Export from claude-mem by running `scripts/export-memories.ts` from a clone of the `claude-mem` repository with Node and the `claude-mem` worker service running:

```sh
npx tsx scripts/export-memories.ts "" claude-mem-export.json
kioku import claude-mem-export.json
```

### MCP Memory (`@modelcontextprotocol/server-memory`)

Point `kioku import` directly at your `memory.jsonl` file:

```sh
kioku import memory.jsonl
```

## Any other memory tool (with an agent)

When the source tool is not one of the built-in formats (for example Mem0, Beads, Basic Memory, Supermemory, or plain Markdown notes), ask your agent to translate the exported file into Kioku's native JSONL format (`kioku-import.jsonl`) and import it.

### File format (`kioku-import.jsonl`, version 1)

Line 1 is a JSON header object:

```json
{"kioku_import": 1, "source": "mem0", "exported_at": "2026-11-20T12:00:00Z"}
```

Each following non-empty line is one memory JSON object:

```json
{"id": "m-901", "kind": "decision", "title": "Service uses port 4417", "body": "The test service uses port 4417 because 8080 is taken.", "created_at": "2026-11-12T09:15:00Z", "project": "billing-api"}
```

Required fields per record:

- `id`: 1 to 128 ASCII characters in `[A-Za-z0-9._:/#-]`, unique inside `source`. Kioku stores `<source>:<id>` as the record's origin so re-running the import skips already-imported memories.
- `kind`: one of `decision`, `lesson`, `knowledge`, `task`.
- `title`: non-empty UTF-8 text, at most 1,000 bytes.
- `body`: non-empty UTF-8 text, at most 500,000 bytes. If a record exceeds the limit, split it instead of truncating.

Optional fields per record:

- `created_at`: ISO 8601 / RFC 3339 date or UTC timestamp (`YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SS[.fff](Z|+HH:MM|-HH:MM)`), from `2000-01-01` up to today. Omit when the source has no date; never guess a date.
- `project` (or `drawer`): project name used to match an existing Kioku drawer id or alias.
- `state`: `"current"` (default). Records marked `"superseded"`, `"archived"`, or `"deleted"` are skipped and counted.

## Preview, drawers, and apply

1. Run the dry-run preview (writes nothing):

```sh
kioku import export.json
```

2. If the export contains projects that do not match an existing Kioku drawer, the preview lists each project with its memory count and prints the exact commands to create them:

```sh
kioku admin drawer add billing-api --path billing-api
kioku admin drawer add web-store --path web-store
```

You have three choices:

- Create the directories and drawers with the printed commands, then run `kioku import export.json` again to confirm every memory maps cleanly.
- Pass `--to-home` to route unmapped projects into `home` while keeping already-matched projects in their drawers.
- Pass `--drawer <id>` to send every imported memory into one existing drawer.

Running `--yes` while unmapped projects remain (without `--to-home` or `--drawer`) refuses with exit status 1 and writes zero rows.

3. Once the preview matches what you want, run the import in one transaction:

```sh
kioku import export.json --yes
```

4. Check the result with real queries (in a terminal, pass `KIOKU_AGENT=<your-name>` with your owner or agent name; when working through an AI tool, call `memory_search` and `memory_show` instead):

```sh
KIOKU_AGENT=<your-name> kioku search --all <word>
KIOKU_AGENT=<your-name> kioku show <number>
```

Running the same `kioku import ... --yes` command again is safe: already-imported memories (even if later superseded inside Kioku) are skipped and counted.

## What does not transfer

Kioku imports active memories, not the internal machinery of another tool. Every skipped item is counted in the preview before anything is written.

- **History and deleted records:** superseded, archived, and deleted records are always skipped and counted. Only active memories are imported.
- **Engram:** raw sessions, user prompts, vector and sync metadata, pinned flags, and observation relations are not imported.
- **claude-mem:** session summaries, raw sessions, user prompts, embeddings, token counts, and media references are always skipped and counted. Multi-field observations (`subtitle`, `narrative`, `text`, `facts`, `files_modified`) are combined into one plain-text memory body.
- **MCP Memory (`memory.jsonl`):** MCP Memory does not store dates or projects, so imported memories are dated today and routed to `home` (or `--drawer <id>`). Each entity's observations are grouped into one `knowledge` memory and its linked relations are appended as plain text at the end of the body. Malformed JSONL lines fail the import with their line number instead of being dropped.
- **Other tools via an agent:** depends on what the old tool exports. Dates are preserved only when present in the export; cloud-only metadata, embeddings, and internal tables are not kept.
