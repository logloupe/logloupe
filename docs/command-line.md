---
title: Command line
description: The logloupe command-line tool - every command, the global options, JSON output and exit codes, for scripts and servers.
section: Reference
order: 30
---

# Command line

`logloupe` does everything the app does, from a terminal. It uses the same data folder, so a site created in one shows up in the other. It is the way to run Logloupe on a server, from a scheduled job, or from another program.

Every command has `--help`.

## A first run

```
logloupe site add example --host example.com --host www.example.com --timezone Europe/London
logloupe ingest example /var/log/nginx/access.log*
logloupe reports
logloupe report example overview
logloupe report example fake-bots --from 2026-11-01 --to 2026-11-14
```

## Commands

| Command | What it does |
| --- | --- |
| `site add`, `list`, `show`, `set`, `remove` | Create, list, show, change and delete sites. `site timezones [search]` lists the time zone names accepted |
| `ingest <site> <files...>` | Ingest log files, plain or gzip. Takes glob patterns. `--force` replaces files already ingested; `--overlap error`, `skip` or `allow` overrides the site's setting |
| `remote set`, `show`, `remove`, `list` | The server a site's logs are fetched from over SSH |
| `fetch <site>` | Download new and changed logs from that server and ingest them. `--days N` leaves out older files |
| `urls <site> sitemap [URL]`, `import <file>`, `show`, `auto on` or `off`, `clear` | The site's [known URLs](known-urls.md) |
| `reports` | List the reports, their tables and their parameters |
| `report <site> <report>` | Run a report |
| `blocklist <site>` | Print the busiest addresses or networks as a [block list](block-lists.md) |
| `db stats`, `files`, `prune`, `delete-file`, `clear`, `compact` | [Storage](storage.md): sizes, ingested files and clean-up |
| `ranges update`, `status` | The published bot IP lists |
| `geo update`, `status` | The country and network databases |
| `reenrich <site>` | Re-check stored requests against the current lists and databases |
| `mcp` | Serve the reports to an [AI assistant](ai-assistant.md) |

## Running a report

```
logloupe report <site> <report> [options]
```

| Option | Meaning |
| --- | --- |
| `--from`, `--to` | A day (`2026-11-30`) or a day and time (`2026-11-30T14:00`), in the site's time zone. A day alone covers the whole day; an end time is left out, so 14:00 to 15:00 is one hour. With neither, the report covers everything stored |
| `--status CLASS` | A status class: 2, 3, 4 or 5 |
| `--status-code CODE` | One response code |
| `--path-prefix PREFIX` | Paths beginning with this |
| `--ip IP` | An address, an IPv4 /24 or an IPv6 /48 |
| `--source TYPE` | direct, internal, search, ai, social, email, campaign or other |
| `--country ISO`, `--asn N` | A country code, or a network by AS number |
| `--bot NAME` | A bot, such as `googlebot` |
| `--verified STATE` | verified, fake or unverifiable |
| `--referrer TEXT`, `--user-agent TEXT` | Contains this text. `(none)` matches a missing value; start with `=` for an exact match |
| `--granularity hour` or `day` | Bucket size for time series |
| `--threshold RATE` | Bursts only: requests a minute from one address that count as a burst |
| `--match exact` or `loose` | Uncrawled and orphan reports: how URLs are compared |
| `--table NAME` | Return only this table |
| `--sort COLUMN`, `--desc` | Order rows by a column, smallest first, or largest first with `--desc` |
| `--limit N`, `--offset N` | Rows per table (default 100) and where to start |
| `--format table`, `json` or `csv` | Output form. `csv` writes one table: the one named, or the first |

## Global options

| Option | Meaning |
| --- | --- |
| `--data-dir DIR` | Where sites are stored. Otherwise `LOGLOUPE_DATA_DIR`, then the per-user data folder |
| `--offline` | Make no outbound request: use only the stored bot IP lists, and skip reverse DNS and sitemap refreshes |
| `--no-dns` | Skip reverse DNS checks of bots, which are otherwise on |
| `--wait-lock SECONDS` | Keep retrying for this long when another process has the site open |
| `--memory-limit SIZE` | Memory limit for the database, such as `512MB` or `2GB`. Default 512 MB |
| `--threads N` | Worker threads. Default: one fewer than the number of cores, and no more than one per 128 MB of the memory limit, so 4 at the default limit |
| `--json` | Write one JSON document to standard output instead of text |
| `--quiet` | No progress or notes |

## Using it from another program

- `report --format json` writes exactly one JSON document to standard output and nothing else: the report's name, site, range, time zone, tables (columns, rows, totals, row count before paging) and notes. Progress and notes go to standard error.
- Other commands take `--json`.
- On failure with JSON output, the document is `{"schema_version": 1, "error": {"code": "...", "message": "..."}}`. The codes are stable.
- `schema_version` changes if the output changes in a way that would break a reader.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Failure |
| 2 | Usage error |
| 75 | The site is in use by another process. Retry, or pass `--wait-lock` |

Only one process can write to a site at a time, and a site cannot be read while it is being written. A scheduled job that reports on a site should pass `--wait-lock`, or retry on 75.
