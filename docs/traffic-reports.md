---
title: Traffic reports
description: Overview, Sources, Campaigns, Landing pages, Geography and AI referrals, and how Logloupe estimates pages and sessions from a log.
section: Reports
order: 10
---

# Traffic reports

The Traffic group answers how much traffic a site had, how much of it was people, and where it came from.

## How pages, people and sessions are counted

A log records requests, so these are estimates:

- **A page** is a GET request from a browser user agent that returned 200 or 304 and is not a static asset such as an image, style sheet or script.
- **Human** means a browser user agent. **Bot** means a declared bot, a tool or an HTTP library. Empty and unrecognised user agents are in neither.
- **A session** is page views from the same IP address and user agent with gaps under 30 minutes. Visitors behind one shared address are merged.
- **Source** is set per request from its referrer and query string, not per visit, so the later pages of a visit count as internal.

## Overview

Requests, pages, bytes, unique IP addresses, the human and bot split, and status classes, per hour or per day, with a chart. The totals table sums the range.

Start here: a spike in requests with no matching rise in pages is bots or an attack, not visitors.

![The Overview report with its chart and daily figures](images/overview.png)

## Sources

Where page views came from, in three tables:

- **By source type:** direct, internal, search, AI, social, email, campaign or other.
- **By referrer host:** the sites that sent visitors.
- **By referrer URL:** the full referring address.

The referrer tables leave out the site's own pages.

![The Sources report: page views by source type, then by referrer host](images/sources.png)

## Campaigns

Page views by `utm_source`, `utm_medium` and `utm_campaign`, and a second table by ad click ID (such as `gclid`, `fbclid` and `msclkid`) with the network each belongs to.

## Landing pages

The first page of each approximate session, with how many sessions began there, and the same split by source type.

## Geography

Pages and requests by country and by network, with the number of addresses and the human and bot split for each. The network table is the one to read for traffic from hosting providers posing as visitors.

Country and network need the lookup databases from [Settings](settings.md). Requests ingested before they were installed show as unknown until you use **Re-check bots** on the [Storage](storage.md) screen.

## AI referrals

Visits that arrived from an AI assistant, such as ChatGPT, Perplexity, Claude, Gemini or Copilot: by assistant, and by assistant and landing page.

Only visits that arrive with an assistant's referrer or `utm_source` tag are counted. An assistant that sends neither shows up as direct traffic.

![The AI referrals report: page views by assistant, and by assistant and landing page](images/ai-referrals.png)

This report is about people following a link an assistant gave them. Crawling by AI companies is in the [AI crawlers report](bot-reports.md).
