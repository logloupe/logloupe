---
title: Bot reports
description: All bots, Fake bots, Bot IPs, AI crawlers and Undeclared automation, including browsers coming from hosting networks.
section: Reports
order: 20
---

# Bot reports

The Bots group shows every bot Logloupe recognises, whether each request really came from the operator it claims, and the automation that does not say what it is.

Anyone can send a request that says "Googlebot". Logloupe checks the address each one came from against the ranges the operator publishes, and marks it **verified**, **fake** or **unverifiable**. [Bot verification](bot-verification.md) explains how.

## All bots

Every registered bot seen in the range: its operator and kind, hits, bytes, distinct URLs, errors, and how many of its requests were verified, fake or unverifiable. A second table sums by kind, and a chart shows hits per kind over time.

Kinds are search, AI training, AI search, AI user (a fetch made because a person asked an assistant about a page), SEO tool, monitor, social and other.

![The All bots report: a chart of hits per kind of bot, and each bot with its verified, fake and unverifiable requests](images/bots.png)

## Fake bots

Requests that used a registered bot's user agent from an address outside that operator's published ranges.

- **By bot:** which bots are being impersonated, and from how many addresses.
- **By IP:** each address, with its network, country and how much it requested.
- **Paths:** what the fakes asked for.

Tick addresses in the By IP table to build a [block list](block-lists.md).

![The Fake bots report: which bots are impersonated, and the addresses doing it](images/fake-bots.png)

## Bot IPs

Activity per IP address for registered bots, with the verdict for each address. Set the **Bot** filter to look at one bot.

## AI crawlers

Crawling by AI companies, split three ways:

- **AI training:** crawlers collecting pages to train models.
- **AI search:** crawlers building an assistant's search index.
- **AI user:** fetches that happen when a person asks an assistant about a page.

Tables give hits, bytes and URLs per bot and per kind, and the URLs each bot fetched most.

![The AI crawlers report: each AI company's crawlers by kind, with hits and verification](images/ai-crawlers.png)

## Undeclared

Automation that does not announce itself as a known bot.

- **By agent** and **By IP:** command-line tools, HTTP libraries, empty user agents and unrecognised ones.
- **Hosting networks** and **Hosting IPs:** requests with an ordinary browser user agent that came from a hosting or cloud network. Real people's browsers are rarely on those networks, so this is where scrapers disguised as browsers show up.

The hosting networks table lists every such network, because scraping spread thinly over many addresses only shows there. The hosting IPs table lists addresses with 20 or more page requests, with how many different user agents each sent; one address sending dozens of different browsers is a strong sign.

Treat the hosting tables as leads rather than verdicts. People using a VPN are real visitors on hosting addresses, and a network that sells both hosting and home broadband gets a single verdict.

The hosting tables need the network lookup database from [Settings](settings.md).
