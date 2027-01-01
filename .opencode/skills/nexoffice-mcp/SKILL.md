---
name: nexoffice-mcp
description: Control NexOffice via MCP — read and search the document currently open in the GUI and audit agent operations from the operation log. Use when an agent needs to read a spreadsheet, word paragraph, slide, or PDF page inside a running NexOffice window.
---

# NexOffice MCP

`nexoffice-cli mcp` is the unified stdio MCP server for NexOffice: headless engines for all
four apps under the `sheet.*` / `deck.*` / `word.*` / `pdf.*` prefixes, plus `host.*` tools
that operate on the running GUI window over a local Named Pipe (no network connections).

## Starting the server

```
nexoffice-cli mcp --automation-read-root <DIR> --automation-write-root <DIR> [--pipe <NAME>] [--op-log <FILE> | --no-op-log]
```

- `--automation-read-root` and `--automation-write-root` are **required**: every read/write
  path outside these two roots is rejected at the shared gate and again inside each engine.
- `--op-log <FILE>`: write the operation log to that exact file. `--no-op-log`: disable
  logging. With neither flag, the GUI setting "Agent operation log (MCP)"
  (Settings → Tools) decides; the default log file is
  `<write-root>/nexoffice-mcp-log.jsonl`.

## Working principles

1. **Discover first:** always call `tools/list` to learn the available tools instead of
   guessing names. Upstream engine tool names can change when dependencies are repinned
   (see `docs/PINS.md`).
2. **Read by structure, never load whole documents:** for long documents, follow
   `host.active_outline` (orient) → `host.search_active` (keyword hits with short excerpts)
   → read only the matching section. `host.read_active` is the last resort (document head,
   capped at 8,000 characters). Context cost scales with hits, not document size.
3. **Every operation is logged:** each tool call appends one JSONL record with `ts`, `tool`,
   `ok`, and the involved paths — never document content. Check the log to audit what ran.
4. **Stay inside the roots:** if a needed path is outside the two startup roots, stop and
   report it — never bypass the guard with relative paths or symlinks.

## `host.*` tools (running GUI window)

| Tool | Parameters | Returns |
|---|---|---|
| `host.roots` | — | Current `read_root`, `write_root`, `pipe` |
| `host.open_in_app` | `path` (inside read root) | Opens the file in the running NexOffice window |
| `host.active_document` | — | `kind`, `title`, `path`, `dirty` of the active tab |
| `host.read_active` | — | Bounded text hint of the open document |
| `host.active_outline` | — | Structural outline (paragraph previews, sheet names, slide titles, page count when supported) |
| `host.search_active` | `query` | Bounded hits with locations and short excerpts |

Current support: `read_active` / `active_outline` / `search_active` are implemented for
**Word** only (search over body paragraphs). Other modules return `no_active_text` /
`no_outline` / `no_match` errors — when that happens, fall back to the headless engine
tools (`word.*`, `sheet.*`, `deck.*`, `pdf.*` after `tools/list`) instead of repeating
the same call. If the GUI is not running, host tools fail with a clear pipe connection
error; use the headless path only.

## Checking the log

Read the log file (default `<write-root>/nexoffice-mcp-log.jsonl`, or the path passed to
`--op-log`) to confirm which commands ran, on which files, and whether they succeeded.
One line is one JSON object:
`{"ts": <unix seconds>, "tool": "<name>", "ok": true|false, "paths": ["…"]}`.

## Known limitations

- No direct editing of the open GUI document yet (phase 2 of `docs/AI-INTEGRATION.md`);
  edits currently go through each engine's headless tools.
- Text returned from the GUI is length-bounded; keyword search is the primary way to
  handle long documents.
