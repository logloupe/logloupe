---
title: Block lists
description: Turn the addresses and networks in any Logloupe table into a block list for nginx, Apache or a firewall. Verified bots and your own server are always left out.
section: Reports
order: 60
---

# Block lists

Any table that lists addresses or networks can be turned into a block list to paste into a server or firewall configuration. Logloupe only produces the text. It never applies a block anywhere.

## In the app

Tables with addresses or networks have a tick box on each row: for example the By IP tables in [Fake bots](bot-reports.md), [Top IPs](abuse-reports.md) and [Bursts](abuse-reports.md).

1. Tick the rows to block, or the box in the heading for every row on the page.
2. Choose a style:
   - **Plain list:** one address or network per line.
   - **nginx deny:** `deny` lines for an nginx configuration.
   - **Apache Require:** a `<RequireAll>` block with a `Require not ip` line per entry, for Apache.
3. Check the preview, then choose **Copy**.

Only addresses and networks can be ticked. A provider or "the whole site" cannot be blocked from here.

![Five addresses ticked in the Fake bots report, with the block list shown as nginx deny lines and a Copy button](images/block-list.png)

## What is always left out

- **Verified bots.** An address or network with verified bot traffic in the site's data is never included, so a list cannot block a real search engine by accident.
- **The server's own addresses** and other local addresses.

The preview says what was left out and why. If everything you selected was left out, it says so.

## From the command line

`logloupe blocklist` prints the busiest addresses or networks matching the filters:

```
logloupe blocklist example --from 2026-11-14T14:00 --to 2026-11-14T15:30 --style nginx
logloupe blocklist example --verified fake --by network --min-hits 50
```

| Option | Meaning |
| --- | --- |
| `--by ip` or `--by network` | Single addresses, or their /24 (IPv4) and /48 (IPv6) networks. Default `ip` |
| `--style plain`, `nginx` or `apache` | The output form. Default `plain` |
| `--min-hits N` | Only entries with at least this many requests. Default 100 |
| `--limit N` | At most this many entries, busiest first. Default 1000 |

It takes the same date range and filters as `logloupe report`.

## Before you paste

Read the list. A block list built from the busiest addresses during an incident can include a monitoring service, an office address or a partner's integration. The **Top IPs** table shows the network owner and user agent for each address; check anything you do not recognise.
