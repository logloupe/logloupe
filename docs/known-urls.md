---
title: "Known URLs: uncrawled, orphan and sitemap changes"
description: Compare what search engines crawled with the pages in your sitemap - find pages they missed, pages they found that you did not list, sitemap entries that redirect, and what changed in the sitemap over time.
section: Reports
order: 40
---

# Known URLs: uncrawled, orphan and sitemap changes

New in 0.4.0.

A log shows what crawlers fetched. A sitemap says what the site wants crawled. Logloupe stores the second as the site's **known URLs** and compares the two in three reports:

- **Uncrawled URLs:** in the sitemap, but no search crawler fetched them.
- **Orphan URLs:** fetched by search crawlers, but not in the sitemap.
- **Sitemap changes:** what was added to and removed from the sitemap over time.

Logloupe never crawls the site. It reads the sitemap and the logs.

## Setting up known URLs

Known URLs are part of a site's settings. On the **Sites** screen, choose the pencil on a site and look under **Known URLs**.

![The Known URLs panel in a site's settings: how many URLs are known, the sitemap address, Fetch sitemap, Import a list, and the switch that keeps the sitemap up to date](images/known-urls-panel.png)

### From the sitemap

Leave **Sitemap address** empty and choose **Fetch sitemap**. Logloupe looks for it: the `Sitemap:` lines in the site's `robots.txt` first, then `/sitemap.xml`, `/sitemap_index.xml` and `/wp-sitemap.xml`. If it finds nothing, the box asks for the address; type it and fetch again.

- Sitemap index files are followed, and gzip and plain-text sitemaps are read.
- The address you used is remembered and shown next time.
- If any sitemap in the set cannot be read, nothing is changed. A list with a part missing would report that part's pages as orphans.
- Addresses on a host that is not one of the site's hostnames are left out, and a note names those hosts. If one of them is this site too, add it to the site's **Hostnames** and fetch again.
- If the server answers 403, a firewall is probably refusing a client it does not recognise. Save the sitemap from a browser and import the file.

The fetch is a request to your own site, made with the user agent `Logloupe/<version>`.

### From a list

**Import a list** takes:

- a text file with one address or path per line;
- a CSV file whose first row names a column `URL`, `Address`, `Loc`, `Path` or `Page`, such as an export from a crawling tool;
- a sitemap saved to disk.

Imported URLs are kept alongside the sitemap's, and a URL is known if either has it. Importing again replaces the last import.

### Keeping the sitemap up to date

Once a sitemap has been fetched, **Keep the sitemap up to date** is on. Before each ingest or log fetch, Logloupe fetches the sitemap again if its copy is more than a day old, the same rule it uses for bot IP lists. Working offline skips it, and a refresh that fails never stops the ingest: it is reported as a note. Turn the switch off for a site whose sitemap is slow or blocked.

**Forget all** removes the site's known URLs and the record of sitemap changes.

## Exact and loose matching

By default a known URL is matched **exactly**, path and query string together. `/page` and `/page/` are different URLs, as they are to a crawler. A well set up site redirects the other forms to one, so a mismatch is worth knowing about, and the reports point near misses out:

- An uncrawled URL shows **fetched as**: the address crawlers did fetch that differs only by a trailing slash or letter case, with the status it answered.
- An orphan shows **known as**: the listed URL it nearly matches.

On either report, **Ignore trailing slashes and letter case** switches to loose matching: near misses then count as the same URL, and those columns are left out. The query string still has to match.

## Uncrawled URLs

Counts the same crawlers as the other [SEO reports](seo-reports.md): verified search engine crawlers, unless you filter.

![The Uncrawled URLs report: the matching switch, and known URLs that were not fetched, with the sitemap file each is in and the address that was fetched instead](images/uncrawled.png)

- **URLs:** known URLs none of them fetched in the range, with the sitemap file that lists each (**source**), the last-modified day the sitemap gives, **listed since** (the day a fetch first found it in the sitemap), and **last crawled**. Last crawled looks through every stored log, not only the range: when it is empty, no stored log shows a fetch at all. The totals give known, crawled and uncrawled.
- **Problems:** known URLs the crawlers did fetch, exactly as listed, whose last answer was a redirect or an error. A sitemap should list only addresses that answer with the page itself, so each row is a wrong entry in the sitemap or a fault on the site.
- **By sitemap:** known, crawled and uncrawled per sitemap file. Sitemap plugins usually write one file per type of page, so this shows which kind is being passed over.
- **Directories:** the same per top-level directory.

The **Path starts with** filter narrows the known URLs as well as the crawl.

![The Problems and By sitemap tables: sitemap URLs that answered with a redirect or an error, and counts per sitemap file](images/uncrawled-problems.png)

## Orphan URLs

- **URLs:** pages the crawlers fetched that are not known, with hits, how many crawlers, first and last seen, and the last status.
- **Directories:** where they are.

An orphan is a page that answered successfully the last time it was fetched. Assets, robots.txt, sitemaps, and URLs whose last answer was an error or a redirect are left out. URLs with a query string are left out too, and counted in a note: [Crawl waste](seo-reports.md) groups those by pattern.

Orphans are often old pages that are still live, pagination and archive pages, or pages that should be in the sitemap and are not.

![The Orphan URLs report: pages search crawlers fetched that are not in the sitemap](images/orphan-urls.png)

## Sitemap changes

Each fetch of the sitemap is compared with the one before.

- **Changes:** every URL a fetch found added or removed, with the sitemap file, the last-modified day, and the last time a verified search crawler fetched it. A removed page that is still being crawled, or a new page crawlers have not found, stands out here.
- **Fetches:** each fetch, with how many URLs it held and how many were added and removed.

The first fetch is where the record starts, so changes appear from the second fetch on. **Noticed** is when the fetch ran, not when the site changed: a change is seen at the next fetch, so the record is as detailed as the fetches are frequent. The date range does not narrow this report.

![The Sitemap changes report: URLs added and removed, with when each was last crawled, and the list of fetches](images/sitemap-changes.png)

## From the command line

```
logloupe urls example sitemap
logloupe urls example sitemap https://www.example.com/sitemap_index.xml
logloupe urls example import urls.csv
logloupe urls example show
logloupe urls example auto off
logloupe report example uncrawled
logloupe report example orphan-urls --match loose
logloupe report example sitemap-changes
```
