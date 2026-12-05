---
title: Sites
description: Add, edit and delete sites, and what each site setting does - hostnames, time zone, retention, overlapping files, a caching CDN, and known URLs.
section: Managing a site
order: 10
---

# Sites

A site is one website's logs. Each site is a single database file on your computer, so deleting a site frees its disk space at once and sites never mix.

The **Sites** screen lists every site with its hostnames, number of requests, first and last request, size on disk, retention and time zone. The selector at the top of the left menu chooses which site the reports show.

![The Sites screen](images/sites.png)

## Adding and editing

**Add site** creates one. The pencil on a site opens the same form to change it.

![The form for editing a site: hostnames, time zone, retention, overlapping files, the CDN switch, and the Known URLs panel](images/site-edit.png)

### Name

A short name, such as `example.com`. Lowercase letters, digits, dots, dashes and underscores. It is used as the file name and cannot be changed later.

### Hostnames

The site's own hostnames, separated by commas: usually the bare domain and `www`. They decide two things:

- a visit referred from one of them counts as **internal** in the traffic reports;
- an address in a sitemap or URL list is only accepted when it is on one of them.

Changing hostnames does not change rows already ingested. Ingest the files again with **Replace files already ingested** to apply the change.

### Time zone

The clock reports are shown in: what a day and an hour mean, and what From and To refer to. Type a city or region to search.

It does not have to be the server's time zone. Every log line records its own offset, so a server on New York time can be read in London time.

### Retention

- **Keep everything:** nothing is deleted automatically.
- **Keep raw rows for N days:** individual requests older than that are deleted after each ingest. Daily totals are kept, so the Overview still covers the older days; reports that need individual requests say that part of the range has been pruned.
- **Analyse then discard:** the site's data is cleared at the start of the next ingest. For looking at one log without keeping it.

### Files that overlap ones already ingested

What happens when a file covers a time range the site already has:

- **Ask (stop with an error):** the ingest stops and offers the two choices below.
- **Skip lines already covered.**
- **Ingest everything.**

### Behind a caching CDN

Turn this on when the site is behind a CDN that answers requests itself, such as Cloudflare with caching. The server's log then holds only the requests that reached the server, and every report carries a note saying so.

### Known URLs

When editing a site, the **Known URLs** panel is under the other settings: fetch the site's sitemap, import a list of URLs, and keep the sitemap up to date. These take effect as soon as you use them; **Save** is for the settings above. See [Known URLs](known-urls.md).

## Deleting a site

The bin on a site deletes its database, with all ingested rows. It cannot be undone. Your original log files are not touched.

## A site that says "In use"

Only one program can write to a site at a time. A site being ingested by the command-line tool, or by another copy of the app, shows **In use** until that finishes.
