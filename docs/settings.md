---
title: Settings
description: Bot IP lists, reverse DNS checks, the default date range, country and network lookup, connecting an AI assistant, and appearance.
section: Managing a site
order: 50
---

# Settings

**Settings** holds what applies to the whole app. Settings for one site, such as its time zone and sitemap, are in that site's form on the [Sites](sites.md) screen.

![The Settings screen: the bot IP ranges table, Reverse DNS checks and the Default date range](images/settings.png)

## Bot IP ranges

The address lists that bot operators publish, which Logloupe uses to tell real bots from fakes. The table shows each operator with its number of prefixes, when the list was last fetched, and whether it is fresh or stale.

The lists are refreshed before an ingest when they are more than a day old. **Update now** fetches them at once and then re-checks the selected site's stored requests against them. For other sites, use **Re-check bots** on their [Storage](storage.md) screen.

Prefixes an operator has withdrawn are kept with the date they left its list, so older logs are judged against what was published at the time. See [Bot verification](bot-verification.md).

## Reverse DNS checks

Some operators, such as Amazon, Yandex and Baidu, publish no address list. Their bots can only be verified by looking up each address's reverse name and confirming that it points back.

This sends those addresses, and only those, to your DNS resolver. Results are kept for 30 days. It is on by default; turn it off if no address should leave your computer, and those bots then stay unverifiable.

## Default date range

New in 0.4.0.

What reports cover when you have not chosen dates:

- **Last 7 days of data**
- **Last 30 days of data** (the default)
- **Everything**

The days are counted back from the newest day in the site's logs, not from today, so an old log still shows something. A shorter range keeps reports quick as a site's history grows. On any report you can change the From day, or remove it to look at everything.

## Country and network lookup

Adds a country and a network owner to every address. **Download** fetches the free DB-IP Lite databases (about 10 MB), then fills them in for the selected site's stored requests. Update them now and then; they are published monthly.

Several reports depend on this: [Geography](traffic-reports.md), the network columns in [Top IPs](abuse-reports.md), and browsers from hosting networks in [Undeclared](bot-reports.md).

To use MaxMind's GeoLite2 instead, put your own `GeoLite2-Country.mmdb` and `GeoLite2-ASN.mmdb` in the `geo` folder inside the data folder. They take priority.

IP geolocation by [DB-IP](https://db-ip.com).

## Use with an AI assistant

Shows the exact text to paste into Claude Desktop or Claude Code so that an assistant can read your reports. See [Using Logloupe from an AI assistant](ai-assistant.md).

## Appearance

Light, dark, or follow the system setting.

## About

The version, and the data folder where sites are stored.

## From the command line

```
logloupe ranges update
logloupe ranges status
logloupe geo update
logloupe geo status
```

`--no-dns` skips reverse DNS checks for one command, and `--offline` skips every outbound request.
