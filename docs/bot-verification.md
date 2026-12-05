---
title: Bot verification
description: How Logloupe decides whether a request that claims to be Googlebot, GPTBot or another known bot really came from that operator - verified, fake or unverifiable.
section: Reference
order: 10
---

# Bot verification

A user agent is only a claim. Anyone can send a request that says it is Googlebot, and scrapers do, because sites treat search engines kindly. Logloupe checks each claim against what the operator publishes and records one of three verdicts with the request.

| Verdict | Meaning |
| --- | --- |
| **Verified** | The request came from an address the operator says is theirs |
| **Fake** | The operator publishes its addresses, and this one is not among them |
| **Unverifiable** | There is nothing to check the claim against |

The **Bot address** filter narrows any report to one verdict, and [Fake bots](bot-reports.md) lists the fakes.

## How a request is checked

For a request whose user agent names a known bot, the first rule that fits decides:

1. The address is inside the operator's currently published ranges: **verified**.
2. The address is inside a range the operator has since withdrawn, but which was still published on the day of the request: **verified**.
3. The operator names the domains its crawlers' addresses resolve to, and reverse DNS checks are on: the address's reverse name must end in one of those domains, and looking that name up must return the same address. A pass is **verified**. A lookup that fails or times out is not treated as a failure.
4. The request is from long before Logloupe first fetched that operator's list: **unverifiable**, because there is no record of what the ranges were then.
5. The operator publishes ranges, or the reverse DNS check gave a clear "no": **fake**.
6. Otherwise: **unverifiable**.

Verification is by operator, and the name is by bot. OpenAI's lists are checked together, so a GPTBot user agent arriving from an address OpenAI lists for another of its crawlers is still verified.

## Which bots can be verified

| Operator | Bots | Checked against |
| --- | --- | --- |
| Google | Googlebot (and Image, Video, News), AdsBot, Storebot, Mediapartners, Google-InspectionTool and the user-triggered fetchers | Google's published lists, each kind against its own |
| Microsoft | Bingbot and related | Bing's published list |
| OpenAI | GPTBot, OAI-SearchBot, ChatGPT-User, OAI-AdsBot | OpenAI's published lists |
| Anthropic | ClaudeBot, Claude-User, Claude-SearchBot | Anthropic's published list, plus a range registered to Anthropic that the list leaves out |
| Perplexity | PerplexityBot, Perplexity-User | Perplexity's published lists |
| Apple | Applebot | Apple's published list |
| Common Crawl | CCBot | Common Crawl's published list |
| Meta | Meta-ExternalAgent, facebookexternalhit and related | The routes Meta's network announces, as Meta's documentation directs |
| Amazon, Yandex, Baidu | Their crawlers | Reverse DNS only |

Bots with neither a published list nor a documented reverse DNS domain stay unverifiable: DuckDuckGo, most SEO tools and social preview fetchers among them. Unverifiable does not mean suspicious. It means Logloupe cannot tell.

## Keeping the lists current

- The lists are refreshed before an ingest when they are more than a day old, and from [Settings](settings.md) with **Update now**.
- A fetched list is refused if it is suspiciously short, fails to parse, or contains an implausibly broad range. The previous copy is kept.
- When an operator drops a range, Logloupe keeps it with the date it left, so that an old log is judged by what was published at the time.
- A new install trusts each list to describe the 30 days before it was first fetched. Without that, nothing in your first logs could be called fake.

## Re-checking stored requests

A verdict is stored with each request when it is ingested. When the lists change, **Re-check bots** on the [Storage](storage.md) screen, or `logloupe reenrich <site>`, runs the check again over stored requests.

## What verification is used for

- The [SEO reports](seo-reports.md) count verified search crawlers only, so a scraper calling itself Googlebot does not distort the crawl figures.
- A [block list](block-lists.md) never includes an address with verified bot traffic.
- Because Logloupe checks some bots that a CDN's own bot rules do not, it can find fakes that passed those rules.
