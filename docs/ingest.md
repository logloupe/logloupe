---
title: Ingesting logs
description: Add access log files to a site, what happens to files you have already added, and what the results mean.
section: Managing a site
order: 20
---

# Ingesting logs

Ingesting reads log files into a site. The **Ingest** screen adds files from this computer; it can also [fetch them from a server](fetch-from-a-server.md).

## Adding files

Drop log files onto the window, or use **Choose files**, then **Start ingest**. Plain and gzip files both work, and you can add many at once.

![The Ingest screen: the area to drop files on, and the Fetch from a server panel](images/ingest.png)

Logloupe reads the combined log format: nginx's and Apache's default, and what cPanel provides. It detects the format from the first lines of each file. A file in another format is refused with a message rather than ingested wrongly. Custom log formats are not supported yet.

## Files you have already added

- **The same file again** is skipped.
- **A log that has grown** since last time only adds its new lines. You can ingest a live `access.log` as often as you like.
- **A file that covers a time range the site already has**, without being the same file, is handled by the site's overlap setting. By default the ingest stops and asks whether to skip the lines already covered or ingest everything. See [Sites](sites.md).

**Replace files already ingested** ingests a file again from scratch, replacing its rows. Use it after changing a site's hostnames.

## What happens before an ingest

Unless you are working offline, an ingest first:

- refreshes the **bot IP lists** if they are more than a day old, so that bots are checked against current ranges;
- fetches the site's **sitemap** again if a sitemap has been set up and its copy is more than a day old. See [Known URLs](known-urls.md).

The progress panel says when either is happening. **Work offline** skips both and uses what is stored. Bots are then checked against the lists you already have.

## During an ingest

The panel shows the file being read, how far through it is, and the rows read so far. **Cancel** stops it; nothing from the file in progress is kept, and files already finished stay.

Reports for that site cannot load until the ingest ends.

## Results

Each file is listed with one of:

- **Ingested:** read in full.
- **Resumed:** a file seen before that had grown; only the new lines were added.
- **Already ingested:** nothing new.
- **Empty.**

For an ingested file you also see rows added, **bad** rows (lines that could not be parsed) and **skipped** rows (dropped by the overlap setting), the format, and the time taken. A few bad lines are normal: scanners send garbage. The first unreadable lines are shown so you can see whether it is garbage or a format problem.

A line under the results says what happened to the bot IP lists: updated, already up to date, or not refreshed.

## As each line is read

Logloupe works out, and stores with the request:

- what kind of client sent it (browser, bot, tool, library);
- for a claimed bot, whether its address is [verified](bot-verification.md);
- country and network, when the lookup databases are installed (see [Settings](settings.md));
- where the request came from (search, AI assistant, social and so on), and whether it counts as a page.

If the lists or databases change later, **Re-check bots** on the [Storage](storage.md) screen brings stored rows up to date.

## From the command line

```
logloupe ingest example /var/log/nginx/access.log*
logloupe ingest example old.log.gz --overlap skip
logloupe ingest example access.log --force
```
