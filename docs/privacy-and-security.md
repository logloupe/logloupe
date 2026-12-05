---
title: Privacy and security
description: What Logloupe stores, every outbound request it can make and how to switch each off, and how it treats log content, sitemaps and servers as untrusted.
section: Reference
order: 40
---

# Privacy and security

Logloupe runs on your computer and keeps your logs there. It has no account, no telemetry and no update check.

## What is stored, and where

- Each site is one database file in the data folder (on Windows, `%APPDATA%\logloupe`). The folder is shown at the bottom of [Settings](settings.md).
- Requests are stored as parsed fields. The original log lines are not kept.
- No keys, passwords or tokens are stored.

Access logs contain IP addresses, which are personal data. Keep the data folder out of backups and shares you do not control, and use a site's retention setting if you should not keep requests indefinitely: see [Sites](sites.md).

## Every outbound request

Logloupe makes no network request of its own accord. These are all the requests it can make. Each is started by something you do, and each can be switched off.

| Request | When | To switch it off |
| --- | --- | --- |
| Bot IP lists, from each bot operator | Before an ingest when the lists are over a day old, or **Update now** in Settings | **Work offline** on the Ingest screen; `--offline` |
| Country and network databases, from DB-IP | **Download** in Settings | Do not press it. Reports work without, with those columns empty |
| Reverse DNS lookups, to your DNS resolver | During an ingest, for addresses claiming to be a bot that cannot be checked any other way | **Reverse DNS checks** in Settings; `--no-dns` or `--offline` |
| SSH to a server | **Fetch new files** or **Check server**, for a site you have set a server for | Do not set one |
| The site's own sitemap and robots.txt | **Fetch sitemap**, and after that before an ingest when the stored copy is over a day old | **Keep the sitemap up to date** in the site's settings; **Work offline**; `--offline` |

The desktop app bundles its icons and runs under a content security policy that blocks every other connection.

When you connect an [AI assistant](ai-assistant.md), Logloupe still sends nothing, but what the assistant reads from a report goes to the company that runs the assistant.

## Untrusted input

Logloupe treats everything that comes from outside as hostile.

- **Log content.** Paths, referrers and user agents are written by whoever sent the request. They are stored without ever being made part of a database query, and reports open the database read-only with access to other files and the network switched off. CSV exports mark cells that a spreadsheet would run as a formula. The command-line tool replaces control characters before printing.
- **Servers you fetch from.** The server name and paths you enter are checked before they reach `ssh` or the server's shell, and so are the file names the server sends back. A download is cut off the moment it exceeds the size the server announced, and `ssh` runs in a mode that can never sit waiting for a password. Nothing is written to the server.
- **Sitemaps.** A sitemap is whatever the server returns, and it names more addresses to fetch. Only `http` and `https` addresses on the site's own hostnames are requested: a redirect, a sitemap named in robots.txt, or an entry in a sitemap index that points anywhere else is reported and not followed. So a sitemap cannot send the fetch to another site or to something on your local network. Sitemaps are read by a small parser that ignores document type and entity declarations, and download size, unpacked size, file count and URL count are all capped.
- **Published IP lists.** A fetched list is refused if it is too short, fails to parse, or contains an implausibly broad range. Meta's ranges come from a whois query, which is neither encrypted nor authenticated: someone able to tamper with that connection could get addresses wrongly marked as verified Meta bots. They could not get anything marked fake.
- **Site names** are checked wherever they are used, so a name cannot make the tool open or delete a file outside the data folder.
- **Block lists** are built by reading each address and writing it out again, never by passing text through.

## Block lists never apply themselves

A [block list](block-lists.md) is text for you to paste. Logloupe never changes a server or firewall, and it leaves verified bots and the server's own addresses out of every list.

## The installer

The Windows installer is not signed yet, so Windows SmartScreen warns the first time you run it. Releases are built by GitHub Actions from the tagged source, and each release includes `SHA256SUMS.txt` so you can check a download:

```
certutil -hashfile Logloupe_<version>_x64-setup.exe SHA256
```

The source is public at [github.com/logloupe/logloupe](https://github.com/logloupe/logloupe), under the MIT licence.
