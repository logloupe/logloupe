# Logloupe documentation

The user documentation, one page per file. It is written here, next to the code, so that a page can be changed in the same commit as the feature it describes. The website at logloupe.com reads these files and lays them out; it does not keep its own copy.

## For whoever edits these pages

- **Change the page when the feature changes**, in the same commit, as with `TODO.md`. A page that describes something not yet in a published release says so in a line starting "New in" with the version.
- **Describe what is on the screen.** Use the labels the app uses, in the same words and capitals ("Fetch new files", "Bot address"), so a reader can find them.
- **Never use client data.** Examples use `example.com`, invented paths, and the documentation address ranges (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24, 2001:db8::/32).
- **Screenshots come from generated data**, never from a real site. `tools/docs-screenshots.mjs` takes every picture in `docs/images/` from the real app; its first lines say how the demo site is made. Run it again when a screen changes, and check that no picture shows a folder on your own computer.
- **Report tables and columns** can be checked against the build with `logloupe reports --json` and `logloupe report <site> <report> --format json`.

## For the website

Each page starts with front matter:

```yaml
---
title: The page title
description: One sentence for search results and link previews.
section: Start | Reports | Managing a site | Reference
order: 10
---
```

- `section` groups pages in the navigation, in the order Start, Reports, Managing a site, Reference. `order` sorts pages inside a section, lowest first.
- The file name without `.md` is the page's address: `docs/known-urls.md` is `/docs/known-urls/`.
- Links between pages are written as relative Markdown links to the `.md` file (`[Known URLs](known-urls.md)`), so they also work on GitHub. Rewrite them to site addresses when rendering.
- Screenshots are in `docs/images/`, referenced relatively (`![alt text](images/overview.png)`), each with alt text that says what the picture shows. They are 1980 pixels wide (a 1320-pixel window at 1.5 times), so scale them to the column. (`docs/overview.png`, outside that folder, is the picture the repository's README shows, not part of a page.)
- This file is not a page.

## Pages

| Section | Page | File |
| --- | --- | --- |
| Start | Getting started | `getting-started.md` |
| Start | How reports work | `using-reports.md` |
| Reports | Traffic reports | `traffic-reports.md` |
| Reports | Bot reports | `bot-reports.md` |
| Reports | SEO reports | `seo-reports.md` |
| Reports | Known URLs: uncrawled, orphan and sitemap changes | `known-urls.md` |
| Reports | Abuse reports | `abuse-reports.md` |
| Reports | Block lists | `block-lists.md` |
| Managing a site | Sites | `sites.md` |
| Managing a site | Ingesting logs | `ingest.md` |
| Managing a site | Fetching logs from a server | `fetch-from-a-server.md` |
| Managing a site | Storage | `storage.md` |
| Managing a site | Settings | `settings.md` |
| Reference | Bot verification | `bot-verification.md` |
| Reference | Using Logloupe from an AI assistant | `ai-assistant.md` |
| Reference | Command line | `command-line.md` |
| Reference | Privacy and security | `privacy-and-security.md` |
