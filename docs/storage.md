---
title: Storage
description: See what a site has stored, delete a file's rows or old rows, reclaim disk space, and re-check bots against the current lists.
section: Managing a site
order: 40
---

# Storage

The **Storage** screen shows what is stored for the selected site and how to remove it. Nothing here touches your original log files.

![The Storage screen: size on disk, ingested files, Delete old rows and Maintenance](images/storage.png)

## What is stored

Each request is stored as its parsed fields (time, address, path, status, referrer, user agent and so on) with what Logloupe worked out about it. The original log lines are not kept.

For every day, Logloupe also keeps small daily totals, called rollups. They survive when individual requests are deleted, so the [Overview](traffic-reports.md) can still cover old days.

## Ingested files

The top of the screen gives the site's size on disk, its number of requests, the time it covers, and how many days are kept only as rollups.

Below that is every file ingested into the site, with the rows it added, bad and skipped rows, the first and last request in it, and its size.

The bin on a row deletes that file's rows. Use it when the wrong file was added.

## Delete old rows

Removes individual requests dated before a day, in the site's time zone. The daily rollups are kept unless you turn on **Delete the daily rollups for those days too**.

Reports that need individual requests then say that part of the range has been pruned, rather than showing a silently partial answer.

To do this automatically, set the site's retention to a number of days: see [Sites](sites.md).

## Maintenance

- **Compact:** rewrites the site's database to give disk space back. Deleting rows does not shrink the file by itself; compact after a large delete.
- **Re-check bots:** runs bot verification, client classification and the country and network lookup again over the stored rows, with the current bot IP lists and databases. Use it after installing or updating the lookup databases, or when the lists have changed. Updating the lists or databases from [Settings](settings.md) does this for the selected site automatically.
- **Clear data:** deletes all rows and rollups but keeps the site and its settings.

## Where the data lives

Each site is one file in the data folder, shown at the bottom of [Settings](settings.md). On Windows that is `%APPDATA%\logloupe`. The app and the command-line tool use the same folder.

Access logs contain IP addresses, which are personal data. Keep the data folder out of backups and shares you do not control.

## From the command line

```
logloupe db stats
logloupe db files example
logloupe db prune example --before 2026-10-01
logloupe db delete-file example 12
logloupe db compact example
logloupe reenrich example
```
