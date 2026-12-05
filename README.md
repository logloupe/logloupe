# Logloupe (`logloupe`)

Analyses web server access logs: traffic sources, bots, abuse and crawl problems. It checks crawlers against the IP ranges their operators publish and against reverse DNS, so a real Googlebot can be told from something pretending to be one, finds bursts of traffic and what caused them, and writes block lists for nginx and Apache. Everything stays on your machine.

![The Logloupe desktop app showing the Overview report for one day: a chart of requests, pages, human and bot traffic by the hour with a spike at 13:00, and the hourly figures in a table below](docs/overview.png)

*One day of a site's traffic, with a spike at 13:00. The Bursts report then shows which network caused it. Screenshot from generated demo data.*

One Rust engine (`crates/core`) with a command-line tool (`crates/cli`) and a desktop app (`crates/app`). The full design is in [spec.md](spec.md), and what is done and what is left is in [TODO.md](TODO.md).

Status: **early release.** Working today: ingest of plain and gzip combined-format logs (nginx, Apache, cPanel), de-duplication, traffic, bot and abuse reports, bot verification, country and network lookup, block lists, fetching logs from a server over SSH, the SEO crawl reports (what verified search crawlers fetched, the errors and redirects they were served, crawl waste, robots.txt and sitemap fetches, Googlebot smartphone against desktop), sortable tables, a time zone picker, and an MCP server so an AI assistant can read the reports. New in 0.4.0: known URLs from a sitemap or an imported list, with the uncrawled, orphan and sitemap change reports; browser user agents coming from hosting networks, in the Undeclared report; report ranges that start and end at a time of day, and a default date range in the app; reverse DNS checks on by default in the command-line tool. Not built yet: custom log formats, and Cloudflare edge logs. The desktop app is only built for Windows so far.

## Download and install

Releases are on the [releases page](https://github.com/logloupe/logloupe/releases).

- **Desktop app (Windows 10 and 11):** download `Logloupe_<version>_x64-setup.exe` and run it. It installs for the current user and needs no administrator rights.
- **Command-line tool (Windows, Linux, macOS on Apple silicon):** download the archive for your system, unpack it and put `logloupe` somewhere on your `PATH`.

The installer is not signed yet, so Windows SmartScreen says "Windows protected your PC" the first time. Choose **More info**, then **Run anyway**. Each release has a `SHA256SUMS.txt` to check the download against (`certutil -hashfile <file> SHA256`).

To update, run a newer installer over the old one; your data is kept. To remove the app, use **Settings > Apps > Installed apps > Logloupe > Uninstall**. Sites and settings live in `%APPDATA%\logloupe` and stay there unless you delete that folder too.

## Quick start

```
logloupe site add example --host example.com --host www.example.com --timezone Europe/London
logloupe ingest example /var/log/nginx/access.log*
logloupe reports
logloupe report example sources
logloupe report example overview --from 2026-11-01 --to 2026-11-14 --format json
logloupe report example bursts --from 2026-11-14T14:00 --to 2026-11-14T15:30
logloupe db stats
```

- With no `--from` or `--to`, a report covers everything stored. The app instead opens on the last 30 days of a site's data, counted back from its newest day; Settings has "Default date range" to make that 7 days or everything.
- `--from` and `--to` take a day or a day and a time, in the site's time zone. A day alone covers the whole day; an end time is left out, so `14:00` to `15:00` is one hour. In the app, the time boxes next to the From and To days do the same.
- The site's time zone is the clock reports are shown in, not necessarily the server's. Each log line records its own offset, so a server on New York time can be read in London time by setting the site to `Europe/London`.

- Data lives in the per-user data directory, or wherever `--data-dir` / `LOGLOUPE_DATA_DIR` points. Each site is one DuckDB file under `sites/`.
- `report --format json` writes exactly one JSON document to stdout (the envelope in spec 7.2). Other commands take `--json`.
- Ingesting a file twice is a no-op. A log that has grown since last time only adds its new lines.
- Exit codes: 0 success, 1 failure, 2 usage error, 75 site in use by another process (retry, or pass `--wait-lock <seconds>`).

## Known URLs: what crawlers missed, and what they found that you did not list

Two SEO reports compare the crawl with the pages a site means to have:

```
logloupe urls example sitemap                 # look for the sitemap: robots.txt, then the usual addresses
logloupe urls example sitemap https://www.example.com/sitemap_index.xml
logloupe urls example import crawl-export.csv # or a list you already have
logloupe urls example show
logloupe report example uncrawled             # known URLs no verified search crawler fetched in the period
logloupe report example orphan-urls           # pages they fetched that are not in the list
```

- `sitemap` follows sitemap index files and reads gzip and plain-text sitemaps. Fetching again replaces what the last fetch stored. If any sitemap in the set cannot be read, nothing is changed, because a list with a part missing would report that part's pages as orphans.
- `import` takes a text file with one address or path per line, a CSV file whose first row names a column `URL`, `Address`, `Loc`, `Path` or `Page` (a Screaming Frog export works as it is), or a sitemap saved to disk. Imported URLs are kept alongside the sitemap's; a URL is known if either has it.
- URLs are matched exactly by default: a different trailing slash, letter case or query string is a different URL. A site should redirect the other forms to one, so the reports point near misses out instead of hiding them: an uncrawled URL shows the address that was fetched instead and what it answered (`/page` listed, `/page/` fetched, or the listed one answering 301), and an orphan shows the known URL it nearly matches. `--match loose` (in the app, "Ignore trailing slashes and letter case") treats them as the same URL.
- The uncrawled report's `problems` table lists URLs in the sitemap that answered the crawlers with a redirect or an error. A sitemap should only list addresses that answer with the page.
- `by_sitemap` counts known, crawled and uncrawled URLs per sitemap file, which usually means per type of page.
- **The sitemap is kept up to date and its changes are recorded.** Once you have fetched a site's sitemap, it is fetched again before an ingest or a log fetch whenever the stored copy is over a day old, the same rule as the bot IP lists. `--offline` skips it, and `logloupe urls example auto off` switches it off for a site. Each fetch records which URLs were added and removed since the one before: `logloupe report example sitemap-changes` lists them with the last time each was crawled, so a removed page that is still being crawled, or a new one not yet found, stands out. The first fetch is where the record starts.
- Addresses on a host that is not one of the site's `--host` names are left out, and the command says which hosts those were.
- The uncrawled report also shows when each URL was last fetched in any stored log, so "not this week" can be told from "never".
- In the app, the same three actions are in the site's settings: on the Sites screen, press the pencil on a site and look under "Known URLs". The address you fetched from is remembered and shown there.
- The sitemap fetch is a request to your own site, made only when you ask, with the user agent `Logloupe/<version>`. If a firewall answers 403, save the sitemap from a browser and import the file.

## Fetching logs from a server

```
logloupe remote set example --host web1 --path '/var/log/nginx/access.log*'
logloupe remote list example        # what is on the server, and what a fetch would download
logloupe fetch example              # download new and changed files, ingest them, delete the copies
logloupe fetch example --days 30    # the first time, on a server with years of archives
```

- `--host` is a host alias from your SSH config, or `user@host`. Logloupe runs your computer's own `ssh` program, so it uses your config, keys and agent. It stores no keys or passwords and never asks for one: **`ssh <host>` must already work in a terminal without asking for anything** (host key accepted, key in the agent or without a passphrase).
- `--path` takes wildcards and can be repeated. Quote it so your own shell does not expand it. Common places: `/var/log/nginx/access.log*`; on cPanel, `~/logs/<domain>-*.gz` for the monthly archives; on ISPConfig, `~/log/*access.log*`.
- The account must be able to read the logs. On Debian and Ubuntu the nginx and Apache logs belong to the `adm` group, so a deploy user usually cannot: `remote list` then reports the files as unreadable. Fix it on the server as root with `usermod -aG adm <user>` (it takes effect at the next login).
- Each file is copied to a temporary file in the data directory, ingested like any local file, then deleted. A file that has not changed since the last fetch is not downloaded again. One that has grown is downloaded in full, but only its new lines are added.
- Nothing is written to the server. The only commands run there are `stat`, `test`, `echo` and `head`.
- A login script on the server that prints text for non-interactive logins breaks the download (it does the same to `scp`); Logloupe detects this and says so.

In the app this is on the Ingest screen, under "Fetch from a server". The design and the rules for what is accepted as a host or path are in [spec.md](spec.md) section 9.

## Using it from an AI assistant (MCP)

`logloupe mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server on standard input and output, so an assistant can read your sites alongside its other data. It offers four tools, all read-only: `list_sites`, `list_reports`, `run_report` (every report, with the same filters, paging and sorting as the command line) and `block_list`. Started as `logloupe mcp --allow-fetch`, it adds a fifth, `fetch_logs`, which lets the assistant pull the latest logs for a site that has a server set up (see below).

**With the desktop app, the quickest way is Settings > "Use with an AI assistant"**, which shows the exact text to paste into Claude Desktop or Claude Code, with a Copy button. The app is its own server (`logloupe-app mcp`), so the command-line tool does not need installing, and the app's window does not have to be open.

With the command-line tool, most clients take a command to run. In their JSON configuration that is:

```json
{ "mcpServers": { "logloupe": { "command": "logloupe", "args": ["mcp"] } } }
```

or, for Claude Code, `claude mcp add logloupe -- logloupe mcp`.

- **Logs on a server:** install `logloupe` there and use `ssh` as the command, for example `"command": "ssh", "args": ["web1", "logloupe", "mcp"]`. SSH does the encryption and the login, and the server opens no port. There is no HTTP transport yet, so a client that can only connect to a URL cannot use it.
- **It uses the same data directory as the app and the CLI.** To point it elsewhere, put `--data-dir <folder>` before `mcp` in the arguments. Do not rely on `LOGLOUPE_DATA_DIR` here: many clients start a server with a cut-down environment that leaves it out. A site that is being ingested at that moment answers "in use"; `--wait-lock 30` makes it wait instead.
- **Nothing can be changed through it unless you say so.** As `logloupe mcp` it cannot ingest, fetch, delete or change settings, it connects to nothing, and a block list is only text: nothing is applied anywhere.
- **`--allow-fetch` adds one tool that does more.** `fetch_logs` does what `logloupe fetch <site>` does: over SSH, it downloads log files that are new or have grown on the server you set up for that site, and adds their requests. The assistant chooses only the site and, optionally, how many days back to look. It cannot name a host or a path, cannot replace rows already stored, and deletes nothing. It needs `ssh <host>` to work without a prompt, as fetching always does, and it first updates bot IP ranges older than a day. The assistant decides when to call it, so leave the flag off if every connection should be one you start yourself. A large first fetch can outlast a client's time limit for a tool call; run `logloupe fetch` yourself the first time.

To try it without an assistant, the MCP Inspector is a test client: `npx @modelcontextprotocol/inspector logloupe mcp` opens a page where you can call each tool by hand, and `npx @modelcontextprotocol/inspector --cli logloupe mcp --method tools/list` prints the tools in a terminal.
- **What the assistant reads leaves your machine.** Logloupe sends nothing, but report rows the assistant reads, IP addresses included, go to whoever runs the assistant, like anything else you show it.
- **Report rows contain text from your logs**, which whoever made each request chose (paths, referrers, user agents). The server tells the assistant to treat that as data, but an assistant that also has tools which can act deserves the usual care. A table is 50 rows unless more are asked for, and never more than 500 at a time.

## Desktop app

`crates/app` is a Tauri 2 app (Vue 3 + Nuxt UI) over the same engine. Its commands call the same functions as the CLI.

```
cd crates/app
pnpm install
pnpm build                                  # builds the frontend into dist/
cd ../..
cargo build --release --workspace           # target/release/logloupe-app(.exe)
```

Run `target/release/logloupe-app`. It uses the same data directory as the CLI, so sites created in one show up in the other (set `LOGLOUPE_DATA_DIR` to point it elsewhere). Only one process can write to a site at a time.

For frontend work, `pnpm dev` serves the UI at http://localhost:1420 with sample data in a plain browser, and `pnpm tauri dev -- --no-default-features` runs the real app against the dev server.

## Bot verification

```
logloupe ranges update          # fetch every operator's published IP lists
logloupe ranges status
logloupe reenrich example       # re-check stored rows against the current lists
logloupe report example fake-bots
```

Ingest refreshes lists older than a day unless `--offline` is given. Bots whose operators publish no list (Amazon, Yandex, Baidu), and addresses outside a published list, are checked by forward-confirmed reverse DNS. This sends those addresses, and only those, to your DNS resolver. Answers are cached for 30 days. It is on by default; `--no-dns` (or `--offline`) skips it, and those bots then stay unverifiable. In the app the switch is "Reverse DNS checks" in Settings. The bot list and its sources are in `crates/core/data/bots.toml`; a copy at `<data-dir>/bots.toml` overrides it.

## Country and network (ASN) lookup

```
logloupe geo update             # download the free DB-IP Lite country and ASN databases (about 10 MB)
logloupe geo status
logloupe reenrich example       # fill in country and network for rows already ingested
logloupe report example top-ips --table by_asn
logloupe report example undeclared --table hosting_networks
```

With network data in place, the `undeclared` report also lists requests that carry a browser user agent but come from hosting networks (data centres, clouds, VPS and VPN providers), which is where scrapers posing as browsers usually run. `hosting_networks` has one row per network; `hosting_ips` has the addresses that asked for 20 pages or more. Some of these are real people on a VPN, so they are leads to look into, not proof. Not in a release yet; build from source to use it.

There is no free list of which networks are hosting ones, so this is decided by rules over the network's AS number and owner's name, in `crates/core/data/hosting.toml`; a copy at `<data-dir>/hosting.toml` overrides it, and the rules apply the next time a report runs. Content delivery networks, company web gateways and anything that looks like a telecoms or university network are left out. To see what the rules make of every network in the installed database, run `cargo run --release -p logloupe-core --example hosting_check` (add `--find <text>` to look up an owner by name).

The app has the same under Settings. To use MaxMind instead, put your own `GeoLite2-Country.mmdb` and `GeoLite2-ASN.mmdb` in `<data-dir>/geo/`; they take priority over the DB-IP files. With no database installed, ingest still works and those columns stay empty.

IP geolocation by [DB-IP](https://db-ip.com), used under its Creative Commons Attribution licence.

## Security and privacy notes

- **Nothing is sent anywhere.** The only outbound requests are the bot IP lists, the DB-IP database download, reverse DNS lookups, SSH connections to a server you have set up for a site, and a fetch of the site's own sitemap (when you ask for one, and after that before an ingest when the stored copy is over a day old). Each is started by the user or can be turned off: `--offline` for all of them, `--no-dns` (or "Reverse DNS checks" in the app's Settings) for reverse DNS alone. The app bundles its icons and runs under a content security policy that blocks every other connection.
- **Fetching over SSH treats both ends as untrusted.** The host and the paths you enter are checked before they reach `ssh` or the server's shell: a host cannot start with `-` (which `ssh` would read as an option), and a path may hold only letters, digits, a few punctuation marks and the wildcards `* ? [ ]`. File names the server sends back are checked the same way and quoted, a download is cut off the moment it exceeds the size the server announced, and `ssh` runs in batch mode so it can never sit waiting for a password.
- **A sitemap is untrusted too.** It is whatever the server returns, and it names more addresses to fetch. Only `http` and `https` addresses on the site's own hosts are requested: a redirect, a sitemap named in robots.txt or a child of a sitemap index that points anywhere else is reported and not followed, so a sitemap cannot send the fetch to another site or to something on your local network. The XML is read by a small parser that ignores DTDs and entity declarations, and downloads, unpacked size, file count and URL count are all capped.
- **Access logs are personal data.** They contain IP addresses. Keep `samples/` and site databases out of version control and backups you do not control.
- **Log content is untrusted.** Paths, referrers and user agents are written by whoever sent the request. They are stored through DuckDB's appender, never spliced into SQL; filter values are escaped; report connections are read-only with DuckDB's external file and network access switched off. CSV exports prefix cells that start with `=`, `+`, `-` or `@` with an apostrophe so a spreadsheet does not run them as formulas. The CLI replaces control characters before printing.
- **Site names are validated** wherever they are used, so a name such as `../other` cannot make the tool open or delete a file outside the data directory.
- **Published IP lists are checked before use**: a fetched list is refused if it is too short, fails to parse, or contains a prefix broader than a /8 (IPv4) or /16 (IPv6). Meta's ranges come from a whois query, which is not encrypted or authenticated; someone able to tamper with that connection could get addresses wrongly marked as verified Meta bots (they could not get anything marked fake, and the breadth check limits how much they could add).
- **Dependency audits** (`cargo audit`, `pnpm audit`) on 2026-11-15 reported no known vulnerabilities in what ships. They flagged two advisories in Tauri's Linux GTK stack (`glib` unsoundness, `proc-macro-error` unmaintained) and one low-severity issue in `esbuild` that affects only the development server.

## Code signing policy

Releases are built by GitHub Actions from the tagged source in this repository ([release.yml](.github/workflows/release.yml)); nothing is built or altered by hand.

The Windows installer is **not signed yet**, so Windows will warn about an unknown publisher when you run the installer; each release comes with a `SHA256SUMS.txt` to check the download against.

- Committers and reviewers: [robwent](https://github.com/robwent)
- Approvers: [robwent](https://github.com/robwent)

Privacy policy: this program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. The requests it can make are listed under "Security and privacy notes" above; each one is started by the user or can be switched off.

## Building

Prerequisites: Rust stable, and a C++ compiler for the bundled DuckDB (on Windows, Visual Studio Build Tools with the "Desktop development with C++" workload).

```
cargo build --release -p logloupe        # binary at target/release/logloupe
cargo test --workspace --release
cargo clippy --workspace --all-targets --release -- -D warnings
```

The first build compiles DuckDB from source and takes 15–20 minutes. Use `--release` for tests as well, so they share that one DuckDB build instead of compiling a second (debug) copy.

## Checking and benchmarking

```
# Parse-only check of a plain-text log with the combined parser
cargo run --release -p logloupe-core --example parse_check -- access.log

# Deterministic synthetic log: browser/bot/tool mix, a fake Googlebot, one burst
cargo run --release -p logloupe-core --example gen_log -- --size 1GB --days 7 --out big.log
```

Real logs used for local checking go in `samples/`, which is git-ignored. Never commit client logs.

## Measured performance

Measured on the development machine (Windows 11, release build, default 512 MB DuckDB memory limit) with a 1 GB synthetic log of 4,582,725 lines from `gen_log --size 1GB --days 7`.

| Measure | Phase 1 |
|---|---|
| Ingest, 1 GB plain log | 22.6–25.6 s (42–47 MB/s, about 190,000 rows/s) |
| Peak resident memory during that ingest | 681 MB |
| Database size | 220–237 MB (about 21% of the log) |
| Re-ingest of the same file (no-op) | 0.35 s |
| `overview` over all 4.6 M rows | 0.80 s |
| `sources` | 0.17 s |
| `campaigns` | 0.20 s |
| `landing-pages` (session window) | 0.72 s |
| `ai-referrals` | 0.18 s |
| Parse only, real nginx logs | about 200 MB/s on one thread |

Not yet measured: gzip input, a 10 GB file (to confirm memory stays flat), and a 30-day, 1 M requests/day site.
