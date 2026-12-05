---
title: SEO reports
description: What verified search engine crawlers fetched, how often, and what the site answered - crawl overview, crawled URLs, errors, waste, robots and sitemaps, and the Googlebot split.
section: Reports
order: 30
---

# SEO reports

The SEO group shows the site as search engines see it: what their crawlers fetched, how often, and what they were served.

The reports that compare the crawl with a sitemap (Uncrawled URLs, Orphan URLs and Sitemap changes) are on their own page: [Known URLs](known-urls.md).

## Who is counted

Unless you filter otherwise, these reports count **search engine crawlers whose address was verified**: Googlebot, Bingbot and the like, checked against the ranges each operator publishes.

- Set the **Bot** filter to look at one crawler, or at a bot of another kind, such as an AI crawler.
- Set **Bot address** to count unverifiable or fake requests instead.
- The notes under each report say how many unverifiable and fake requests were left out.

Some search engines publish no address list and can only be verified by reverse DNS (Yandex and Baidu) or not at all (DuckDuckGo). See [Bot verification](bot-verification.md).

A URL in these reports is the path plus the query string, shown as two columns.

## Crawl overview

- **By bot:** hits, distinct URLs, bytes, redirects and errors per crawler, with when it was first and last seen.
- **Chart:** hits per crawler over time.
- **Directories:** how the crawl divides between the site's top-level directories, as hits and as a share.

![The Crawl overview report: a chart of hits per search crawler, and the crawlers with their URLs, redirects and errors](images/crawl-overview.png)

## Crawled URLs

- **URLs:** every URL the crawlers fetched, with hits, first and last seen, the last status, and the average size.
- **Least crawled:** the same URLs from the other end, fewest fetches first.
- **Largest:** by average response size.
- **Slowest:** by average response time. This table only appears when the log records response times.

## Crawl errors

- **Errors:** URLs that answered a crawler with status 400 or above.
- **Redirects:** URLs that answered 301, 302, 303, 307 or 308. A log does not record where a redirect points.
- **Inconsistent:** URLs that answered with more than one class of status in the range, such as a page that sometimes returns 200 and sometimes 500.

## Crawl waste

How much of the crawl went on things that are not pages. Each request is counted once, in the first category it fits: error, redirect, housekeeping (robots.txt and sitemaps), asset, parameters (a URL with a query string), then page.

- **Summary:** hits and share per category. The total gives the wasted count: errors, redirects and parameterised URLs.
- **Patterns:** the URL patterns behind the waste. A pattern is the URL with every run of digits replaced by `#` and every query value by `…`, so URLs that differ only in an ID or a page number group together.

Assets are not waste in themselves: a search engine needs the style sheets and scripts to render a page.

![The Crawl waste report: the share of crawling spent on errors, redirects and parameterised URLs, and the patterns behind it](images/crawl-waste.png)

## Robots and sitemaps

Fetches of `/robots.txt` and of sitemap files per crawler, with the status codes they got. Google treats a robots.txt that answers with a server error as blocking the whole site, so an error here matters more than its count suggests.

## Googlebot split

Which Googlebot fetched the site: Smartphone, Desktop, Image, Video or News, told apart by user agent, as a table and a chart. Google indexes from the smartphone crawler, so it should be doing most of the crawling.

![The Googlebot split report: smartphone against desktop crawling over time](images/googlebot.png)
