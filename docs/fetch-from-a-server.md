---
title: Fetching logs from a server
description: Let Logloupe copy new access logs from your server over SSH and ingest them, using your own SSH keys and config.
section: Managing a site
order: 30
---

# Fetching logs from a server

Logloupe can copy new logs from a server over SSH and ingest them, so you do not have to download them first. It is on the **Ingest** screen, under **Fetch from a server**. Each site has one server.

![The Ingest screen with a server set up: its name and log path, and the Check server and Fetch new files buttons](images/ingest.png)

## What it needs

Logloupe runs your computer's own `ssh` program, with your SSH config, keys and agent. It stores no keys or passwords and never asks for one.

So **`ssh <server>` must already work in a terminal without asking for anything**: the host key accepted, and the key loaded in your agent or without a passphrase.

The account must also be able to read the logs. On Debian and Ubuntu, nginx and Apache logs belong to the `adm` group, so a deploy user often cannot. **Check server** then reports the files as unreadable. To fix it, run this on the server as root, then log in again:

```
usermod -aG adm <user>
```

## Setting it up

Choose **Set up a server** and fill in:

- **Server:** a host alias from your SSH config, or `user@host`.
- **Port:** only if it is not the usual one and not in your SSH config.
- **Log paths on the server:** one per line. Use `*` to match rotated files.

Common paths:

| Server | Path |
| --- | --- |
| nginx | `/var/log/nginx/access.log*` |
| Apache on Debian or Ubuntu | `/var/log/apache2/access.log*` |
| cPanel | `~/logs/example.com-*.gz` for the monthly archives |
| ISPConfig | `~/log/*access.log*` |

## Checking and fetching

**Check server** lists the files that match, with size, date and what a fetch would do with each:

- **New:** not fetched before.
- **Changed:** grown or replaced since the last fetch.
- **Already fetched:** unchanged; it will not be downloaded again.
- **Too old:** outside the limit below.

**Only files changed in the last N days** leaves out old archives. Use it the first time on a server with years of logs.

**Fetch new files** downloads the new and changed files and ingests them, with the same progress, **Cancel** and results as [a local ingest](ingest.md).

## What happens

- Each file is copied to a temporary file on your computer, ingested, then deleted.
- A file that has grown is downloaded in full, but only its new lines are added.
- Nothing is written to the server. The only commands run there read file names, sizes and contents.
- Before the fetch, the bot IP lists and the site's sitemap are refreshed if they are more than a day old. **Do not refresh bot IP ranges or the sitemap first** skips that.

## If it fails

- **It asks for a password or hangs:** it cannot. `ssh` runs in a mode that never prompts, so a server that needs a password fails at once. Make `ssh <server>` work without a prompt first.
- **Files are reported as unreadable:** see the note about the `adm` group above.
- **The download is corrupt or stops at once:** a login script on the server that prints text for non-interactive logins breaks file transfers (it does the same to `scp`). Logloupe detects this and says so.

## From the command line

```
logloupe remote set example --host web1 --path '/var/log/nginx/access.log*'
logloupe remote list example
logloupe fetch example
logloupe fetch example --days 30
```

Quote the path so your own shell does not expand the wildcard.
