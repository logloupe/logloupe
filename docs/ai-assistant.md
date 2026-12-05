---
title: Using Logloupe from an AI assistant
description: Connect Claude or another MCP client to Logloupe so an assistant can read your sites' reports, and what it can and cannot do.
section: Reference
order: 20
---

# Using Logloupe from an AI assistant

Logloupe includes a [Model Context Protocol](https://modelcontextprotocol.io) (MCP) server, so an assistant such as Claude can list your sites, run any report and draft block lists, alongside whatever else it has access to.

The assistant starts Logloupe itself, in the background, whenever it needs an answer. The app's window does not have to be open, and nothing listens on the network.

## Connecting from the app

**Settings > Use with an AI assistant** shows the exact text to use, built from where the app is installed and where its data is, with a **Copy** button for each.

- **Claude Desktop and other apps with a settings file:** add the text to the file. In Claude Desktop it opens from Settings, Developer, Edit Config. If the file already has an `mcpServers` section, add only the `"logloupe"` entry to it. Then restart that app.
- **Claude Code:** run the command shown once in a terminal.

Then ask something, for example "Which bots made the most requests to example.com last week?"

The text points at this copy of the app. If you move or reinstall it somewhere else, copy the text again.

## What the assistant can do

Four tools, all read-only:

| Tool | What it does |
| --- | --- |
| `list_sites` | Lists your sites and what each holds |
| `list_reports` | Lists the reports and their tables |
| `run_report` | Runs any report, with the same date range, filters, sorting and paging as the app |
| `block_list` | Drafts a block list as text. Nothing is applied anywhere |

It cannot ingest files, change settings, delete anything, fetch a sitemap or import a URL list, and it makes no network connections.

## Letting the assistant fetch logs

The switch **Include log fetching in the text below** adds one more tool, `fetch_logs`, by adding `--allow-fetch` to the text. With it, the assistant can download new logs over SSH for a site that has a [server set up](fetch-from-a-server.md), to bring the site up to date before answering.

- **The switch only changes the text.** An assistant that is already set up keeps what it was given. To change it, replace the assistant's settings with the new text.
- The assistant chooses only the site and how many days back to look. It cannot name a host or a path, cannot replace rows already stored, and deletes nothing.
- The assistant decides when to call it. Leave it out if every connection should be one you start yourself.
- A large first fetch can take longer than an assistant will wait. Run the first fetch yourself.

## What to know before you connect

- **What the assistant reads leaves your computer.** Logloupe sends nothing anywhere, but the report rows an assistant reads, IP addresses included, go to the company that runs the assistant, like anything else you show it.
- **Report rows contain text from your logs.** Paths, referrers and user agents are chosen by whoever made each request. Logloupe tells the assistant to treat that text as data, not instructions, but an assistant that also has tools that can act deserves the usual care.
- A table is 50 rows unless the assistant asks for more, and never more than 500 at a time.

## With the command-line tool

The command-line tool is the same server:

```json
{ "mcpServers": { "logloupe": { "command": "logloupe", "args": ["mcp"] } } }
```

or, for Claude Code, `claude mcp add logloupe -- logloupe mcp`. Add `--allow-fetch` after `mcp` for the fetch tool.

- **Logs on a server:** install `logloupe` there and use `ssh` as the command, for example `"command": "ssh", "args": ["web1", "logloupe", "mcp"]`. SSH does the encryption and the login, and the server opens no port.
- **A different data folder:** put `--data-dir <folder>` before `mcp`. Do not rely on an environment variable; many assistants start a server without passing it on.
- A site that is being ingested at that moment answers "in use". `--wait-lock 30` makes it wait instead.

There is no HTTP transport yet, so an assistant that can only connect to a URL cannot use Logloupe.
