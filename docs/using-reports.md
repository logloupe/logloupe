---
title: How reports work
description: The date range, filters, sorting, paging, export and notes that every Logloupe report shares.
section: Start
order: 20
---

# How reports work

Every report screen has the same parts: a date range and filters across the top, one or more tables, sometimes a chart, and notes underneath that say how the numbers are worked out.

## The date range

**From** and **To** at the top set the days a report covers, in the site's time zone. Each has a time box beside it:

- A day alone covers the whole day.
- A start time begins the range at that time instead of midnight.
- An end time stops just before it, so 14:00 to 15:00 is exactly one hour.

Narrowing to the minutes a site struggled is often the quickest way to see what caused it.

With no range chosen, the app fills **From** with the last 30 days of the site's data, counted back from the newest day in its logs rather than from today. Remove the From filter to see everything, or change the default in [Settings](settings.md) to 7 days or everything. A shorter range keeps reports quick when a site has months of logs.

## Filters

**Filters** opens a row of boxes. A filter applies to every report until you remove it, so you can narrow to one bot or one address and then move between reports.

![The filter bar open, with the Bot filter set to googlebot and the "Showing only" strip beneath it](images/filters.png)

| Filter | What it matches |
| --- | --- |
| Status | A class of response code: 2xx, 3xx, 4xx or 5xx |
| Exact code | One response code, such as 504 |
| Source | Where a request came from: direct, internal, search, AI, social, email, campaign or other |
| Path starts with | Requests whose path begins with this, such as `/blog/` |
| IP, /24 or /48 | One address, or an IPv4 /24 or IPv6 /48 network |
| Bot | A bot by name, such as `googlebot` |
| Bot address | Whether a bot's address was verified, fake or unverifiable. See [Bot verification](bot-verification.md) |
| Referrer contains | Text in the referrer. `(none)` matches requests with no referrer |
| User agent contains | Text in the user agent. `(none)` matches requests with none |
| Country code | A two-letter country code, such as `GB` |
| Network (ASN) | A network by its AS number |

Text boxes take effect when you choose **Apply**; the drop-down choices apply at once.

A strip under the bar, **Showing only**, lists every filter in force. Remove one with its ×, or all with **Clear all**. If a table is unexpectedly empty, look there first.

## Clicking a value

In any table, click an address, network, path, referrer, user agent, bot, country or status to show only that in every report. It is the same as typing it into the filter.

## Tables

- **Sorting:** click a column heading. The first click sorts numbers largest first and text A to Z, the second reverses it, and the third returns to the table's usual order. Sorting covers the whole table, not just the rows on screen.
- **Paging:** a table shows 50 rows at a time. The arrows at its top right move through the rest, and the count beside them says how many rows there are.
- **CSV:** exports the whole table, in the order you have sorted it, to a file. Cells that a spreadsheet would treat as a formula are written so that it does not.
- **Totals**, where a table has them, cover every row, not just the page shown.

## Charts

Reports with a time series (Overview, All bots, Status codes, Crawl overview and Googlebot split) draw it as a chart above the tables. It plots per hour for a short range and per day for a longer one; the selector at the top right overrides that.

## View requests

**View requests** opens the individual requests behind whatever the date range and filters currently select, newest first. Use it to see exactly what one address or one bot asked for. The original log lines are not stored; you see the parsed fields.

## Notes

Under the tables, each report lists notes: how a figure is defined, what was left out and why, and anything unusual about the data, such as part of the range having been pruned. They are worth reading once per report.

## When a site is busy

A site cannot be read while logs are being ingested into it. A report opened during an ingest says the site is busy and loads when the ingest finishes.
