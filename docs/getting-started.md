---
title: Getting started
description: Install Logloupe, add a site, ingest an access log and open the first report.
section: Start
order: 10
---

# Getting started

Logloupe reads web server access logs and shows who is requesting a site: people, search engines, AI crawlers, and bots pretending to be something they are not. Everything runs on your own computer. There is a desktop app for Windows and a command-line tool for Windows, Linux and macOS, and both work on the same data.

## Install

Download the latest release from [GitHub](https://github.com/logloupe/logloupe/releases).

- **Desktop app (Windows 10 and 11):** run `Logloupe_<version>_x64-setup.exe`. It installs for the current user and needs no administrator rights. The installer is not signed yet, so Windows SmartScreen says "Windows protected your PC" the first time: choose **More info**, then **Run anyway**.
- **Command-line tool:** unpack the archive for your system and put `logloupe` somewhere on your path. See [Command line](command-line.md).

To update, run the newer installer over the old one. Your sites are kept.

## 1. Add a site

Open the app. With no sites yet, it shows the **Sites** screen. Choose **Add site** and fill in:

- **Name:** a short name for the site, such as `example.com`. Lowercase letters, digits, dots and dashes.
- **Hostnames:** the site's own hostnames, separated by commas, for example `example.com, www.example.com`. Visits referred from these count as internal.
- **Time zone:** the clock you want reports in. It does not have to be the server's: each log line records its own offset.

The other settings can stay as they are. [Sites](sites.md) explains them.

![The Sites screen with one site, showing its requests, date range, size and time zone](images/sites.png)

## 2. Ingest a log

Go to **Ingest** and drop one or more access log files onto the window, or use **Choose files**. Plain and gzip files both work. Then choose **Start ingest**.

Logloupe reads the "combined" log format, which is what nginx and Apache write unless they have been told otherwise, and what cPanel provides.

The first ingest also downloads the IP address lists that search engines and AI companies publish, which is how real bots are told from fakes. See [Ingesting logs](ingest.md).

If your logs are on a server you reach over SSH, Logloupe can fetch them itself: see [Fetching logs from a server](fetch-from-a-server.md).

## 3. Read the reports

The menu on the left groups the reports:

![The Overview report: a chart of requests, bots, people and pages over a week, above the table of daily figures](images/overview.png)

- **Traffic:** how much, from where, and which pages people land on. [Traffic reports](traffic-reports.md)
- **Bots:** every known bot, the fakes, and AI crawlers. [Bot reports](bot-reports.md)
- **SEO:** what search engine crawlers fetched and what they were served. [SEO reports](seo-reports.md) and [Known URLs](known-urls.md)
- **Abuse:** bursts of requests, errors, and the busiest addresses, with block lists you can paste into a server config. [Abuse reports](abuse-reports.md)

[How reports work](using-reports.md) covers the date range, filters, sorting and export, which are the same on every report.

## Optional: country and network names

**Settings > Country and network lookup > Download** adds a country and a network owner to every address, from the free DB-IP Lite databases. Several reports are much more useful with it. See [Settings](settings.md).

## What a log can and cannot tell you

A server log records requests, not people. "Pages" are requests from a browser that returned a page; "sessions" are a guess from the address and the browser. If the site is behind a caching CDN such as Cloudflare, the server log only holds the requests the CDN passed on. Each report says how its numbers are worked out in the notes under its tables.
