---
title: Abuse reports
description: Find what hammered a site - bursts and the incidents behind them, status codes, the busiest addresses and networks, query-string loops, raw requests and referrers.
section: Reports
order: 50
---

# Abuse reports

The Abuse group is for the question "what hit this site, and when". Most of its tables list addresses or networks, and those can be turned into a [block list](block-lists.md).

Two terms used throughout: **errors** counts every response with status 400 or above, and **blocked** counts responses with status 403, 429 or 444, which usually means a rule on the server already refused the request.

## Bursts

Minutes where an address, a network, a provider or the whole site ran far above the site's normal rate, merged into incidents.

- **Incidents:** one row per incident, with its level (address, network, provider or whole site), the target, when it started and ended, how many minutes were bursts, the peak requests per minute, requests, addresses, errors, the path asked for most, what kind of client it was, and for a bot, whether it was verified.
- **Top paths:** what each incident asked for.
- **Status mix:** what the server answered during each incident.

The first note gives the site's normal rate over the range and the rates that count as a burst at each level. Bursts less than 5 minutes apart are one incident.

When the date range starts or ends at a time of day, normal is still measured over the whole days around it. A narrow window is often the incident itself, and would otherwise hide it by raising its own threshold.

A verified bot or the server's own address can cause an incident. Neither ever goes into a block list.

![The Bursts report: incidents with their level, target, start and end, peak rate and top path](images/bursts.png)

## Status codes

- **By status:** each response code with its meaning, hits, addresses and URLs.
- **Chart:** codes over time.
- **Error paths** and **Error IPs:** the URLs and addresses behind the errors.

A rise in 499, 502, 503 and 504 together is the sign of an overloaded server: 499 means the client gave up before the server answered, and the others mean the server or the application behind it could not answer in time. 444 is nginx deliberately closing the connection, usually from a blocking rule.

![The Status codes report: response codes over time and per code](images/status-codes.png)

## Top IPs

The busiest clients, six ways: by address, by network (/24 or /48), by provider (ASN), by country, by user agent and by path. The address and network tables include **peak per minute**: the most requests made in any single minute.

To see what one address or network did in the other reports, click it, or type it into the **IP** filter.

![The Top IPs report: the busiest addresses with their network, country, hits and peak requests per minute](images/top-ips.png)

## Query strings

Query strings grouped to show loops and scraping.

- **By shape:** the query string with every value replaced by `…`, so requests that differ only in their values group together.
- **By parameter:** each parameter, with how many paths use it and its longest value.
- **By path:** paths with the most distinct query strings.

A shape containing a second `?`, or the same parameter many times, is usually a crawler following a broken link round in circles.

![The Query strings report: query strings grouped by shape, showing a crawler stuck in a loop](images/query-strings.png)

## Requests

The individual requests behind the current date range and filters, newest first: time, address, country, network, method, path, query, status, bytes, referrer, user agent, the kind of client, and the verdict for a bot. Every report's **View requests** button opens this screen.

The original log lines are not stored; these are the parsed fields.

![The Requests screen: individual requests with time, address, path, status and user agent](images/requests.png)

## Referrers

Referrers exactly as the client sent them, by full referrer and by host, with every request counted, including those from the site's own pages. This differs from [Sources](traffic-reports.md), which counts page views and leaves internal referrers out.

A browser's referrer for a site's home page ends in a slash, so a bare address without one is usually an automated client.
