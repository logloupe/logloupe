use std::cell::RefCell;
use std::collections::HashMap;

use super::*;
use crate::store::SiteSettings;
use crate::store::testing::TempDataDir;

/// A stand-in web: address to answer. Records what was asked for.
struct Web {
    pages: HashMap<String, Response>,
    asked: RefCell<Vec<String>>,
}

impl Web {
    fn new() -> Self {
        Web {
            pages: HashMap::new(),
            asked: RefCell::new(Vec::new()),
        }
    }

    fn page(mut self, url: &str, body: &str) -> Self {
        self.pages.insert(
            url.to_owned(),
            Response {
                status: 200,
                location: None,
                body: body.as_bytes().to_vec(),
            },
        );
        self
    }

    fn redirect(mut self, url: &str, to: &str) -> Self {
        self.pages.insert(
            url.to_owned(),
            Response {
                status: 301,
                location: Some(to.to_owned()),
                body: Vec::new(),
            },
        );
        self
    }

    fn get(&self, url: &str) -> std::result::Result<Response, String> {
        self.asked.borrow_mut().push(url.to_owned());
        Ok(self.pages.get(url).cloned().unwrap_or(Response {
            status: 404,
            ..Response::default()
        }))
    }

    fn download(&self, hosts: &[&str], url: Option<&str>) -> Result<Downloaded> {
        let hosts: Vec<String> = hosts.iter().map(|h| (*h).to_owned()).collect();
        download(
            &hosts,
            url,
            &|url| self.get(url),
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
    }
}

fn urlset(locs: &[&str]) -> String {
    let entries: String = locs
        .iter()
        .map(|loc| format!("<url><loc>{loc}</loc></url>"))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">{entries}</urlset>"
    )
}

fn paths(downloaded: &Downloaded) -> Vec<&str> {
    downloaded
        .collected
        .known
        .iter()
        .map(|k| k.path.as_str())
        .collect()
}

#[test]
fn urls_split_and_normalise() {
    let url = parse_url(" HTTPS://WWW.Example.com:8443/a b/caf\u{e9}?x=1#top ").unwrap();
    assert_eq!(url.scheme, "https");
    assert_eq!(url.host, "www.example.com");
    assert_eq!(url.authority, "www.example.com:8443");
    assert_eq!(url.target, "/a%20b/caf%C3%A9?x=1");
    assert_eq!(parse_url("http://example.com").unwrap().target, "/");
    assert_eq!(parse_url("http://example.com/a?").unwrap().target, "/a");
    // Escapes already there are kept exactly as written.
    assert_eq!(
        parse_url("http://example.com/%e2%82%ac").unwrap().target,
        "/%e2%82%ac"
    );
    for bad in [
        "",
        "/only/a/path",
        "ftp://example.com/",
        "https:///nohost",
        "https://user:secret@example.com/",
        "https://example.com:port/",
        "https://exa mple.com/",
        "javascript:alert(1)",
    ] {
        assert!(parse_url(bad).is_none(), "{bad}");
    }

    let hosts = vec!["Example.com".to_owned()];
    assert!(same_site("example.com", &hosts));
    assert!(same_site("www.example.com", &hosts));
    assert!(!same_site("example.com.evil.test", &hosts));
    assert!(!same_site("blog.example.com", &hosts));
}

#[test]
fn sitemap_xml_is_read_by_hand() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- made by a plugin -->
<?xml-stylesheet type="text/xsl" href="/sitemap.xsl"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"
        xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">
  <url>
    <loc> https://www.example.com/a/?x=1&amp;y=2 </loc>
    <lastmod>2026-11-30T14:05:00+02:00</lastmod>
    <image:image><image:loc>https://www.example.com/a/photo.jpg</image:loc></image:image>
  </url>
  <url><loc><![CDATA[https://www.example.com/b/?p=<1>]]></loc><lastmod>2026-11-29</lastmod></url>
  <url><lastmod>2026-11-28</lastmod></url>
  <url><loc>https://www.example.com/c&#x2F;d</loc><priority>0.5</priority></url>
</urlset>"#;
    let Parsed::Urls(entries) = parse_xml(xml).unwrap() else {
        panic!("expected pages");
    };
    assert_eq!(
        entries,
        vec![
            Entry {
                loc: "https://www.example.com/a/?x=1&y=2".into(),
                lastmod: Some("2026-11-30T14:05:00+02:00".into())
            },
            Entry {
                loc: "https://www.example.com/b/?p=<1>".into(),
                lastmod: Some("2026-11-29".into())
            },
            Entry {
                loc: "https://www.example.com/c/d".into(),
                lastmod: None
            },
        ]
    );

    // A namespace prefix on the sitemap's own elements is accepted.
    let prefixed = "<s:sitemapindex xmlns:s=\"x\"><s:sitemap><s:loc>https://example.com/1.xml</s:loc>\
                    </s:sitemap></s:sitemapindex>";
    assert_eq!(
        parse_xml(prefixed).unwrap(),
        Parsed::Index(vec!["https://example.com/1.xml".into()])
    );

    // A page that is not a sitemap, such as an error page served with 200.
    let error = parse_xml("<!DOCTYPE html><html><body><loc>x</loc></body></html>").unwrap_err();
    assert!(error.contains("not a sitemap"), "{error}");
    assert!(parse_xml("<urlset><url><loc>https://example.com/").is_err());

    // Entities other than the predefined ones are never expanded.
    assert_eq!(unescape("a &amp; b &lol; &#99; &"), "a & b &lol; c &");

    assert_eq!(
        parse_lastmod("2026-11-30T14:05:00+02:00").as_deref(),
        Some("2026-11-30 12:05:00")
    );
    assert_eq!(
        parse_lastmod("2026-11-30T14:05Z").as_deref(),
        Some("2026-11-30 14:05:00")
    );
    assert_eq!(
        parse_lastmod("2026-11-30").as_deref(),
        Some("2026-11-30 00:00:00")
    );
    assert_eq!(parse_lastmod("last Tuesday"), None);
}

#[test]
fn text_and_gzip_sitemaps() {
    let text = "https://example.com/a\nnot an address\nhttps://example.com/b\n";
    let Parsed::Urls(entries) = parse_sitemap(text.as_bytes()).unwrap() else {
        panic!("expected pages");
    };
    assert_eq!(entries.len(), 2);
    assert!(parse_sitemap(b"hello\nworld\n").is_err());

    let mut packed = Vec::new();
    {
        use std::io::Write;
        let mut encoder =
            flate2::write::GzEncoder::new(&mut packed, flate2::Compression::default());
        encoder
            .write_all(urlset(&["https://example.com/z"]).as_bytes())
            .unwrap();
        encoder.finish().unwrap();
    }
    let Parsed::Urls(entries) = parse_sitemap(&packed).unwrap() else {
        panic!("expected pages");
    };
    assert_eq!(entries[0].loc, "https://example.com/z");
}

#[test]
fn follows_an_index_and_stays_on_the_site() {
    let index = "<sitemapindex>\
        <sitemap><loc>https://www.example.com/pages.xml</loc></sitemap>\
        <sitemap><loc>https://www.example.com/posts.xml</loc></sitemap>\
        <sitemap><loc>https://www.example.com/pages.xml</loc></sitemap>\
        <sitemap><loc>https://other.test/theirs.xml</loc></sitemap>\
        <sitemap><loc>http://192.0.2.7:8080/admin</loc></sitemap>\
        </sitemapindex>";
    let web = Web::new()
        .page("https://www.example.com/sitemap.xml", index)
        .page(
            "https://www.example.com/pages.xml",
            &urlset(&[
                "https://www.example.com/",
                "https://example.com/about/",
                "https://shop.example.com/cart",
                "mailto:someone@example.com",
            ]),
        )
        .page(
            "https://www.example.com/posts.xml",
            &urlset(&[
                "https://www.example.com/blog/one/",
                "https://www.example.com/",
            ]),
        );
    let downloaded = web
        .download(
            &["www.example.com"],
            Some("https://www.example.com/sitemap.xml"),
        )
        .unwrap();
    assert_eq!(paths(&downloaded), vec!["/", "/about/", "/blog/one/", "/"]);
    assert_eq!(downloaded.collected.other_hosts, 1);
    assert_eq!(downloaded.collected.other_host_names, ["shop.example.com"]);
    assert_eq!(downloaded.collected.invalid, 1);
    assert_eq!(downloaded.sitemaps.len(), 3);
    assert!(downloaded.notes[0].starts_with("2 sitemap(s) listed in an index are not on"));
    // Nothing outside the site was asked for, and nothing twice.
    assert_eq!(
        *web.asked.borrow(),
        [
            "https://www.example.com/sitemap.xml",
            "https://www.example.com/pages.xml",
            "https://www.example.com/posts.xml"
        ]
    );
}

#[test]
fn one_unreadable_sitemap_fails_the_whole_fetch() {
    let index = "<sitemapindex>\
        <sitemap><loc>https://example.com/a.xml</loc></sitemap>\
        <sitemap><loc>https://example.com/gone.xml</loc></sitemap>\
        </sitemapindex>";
    let web = Web::new()
        .page("https://example.com/sitemap.xml", index)
        .page(
            "https://example.com/a.xml",
            &urlset(&["https://example.com/"]),
        );
    let error = web
        .download(&["example.com"], Some("https://example.com/sitemap.xml"))
        .unwrap_err();
    assert_eq!(error.code(), "http_error");
    assert_eq!(
        error.to_string(),
        "https://example.com/gone.xml: the server answered 404"
    );

    // An index that names itself does not loop.
    let web = Web::new().page(
        "https://example.com/loop.xml",
        "<sitemapindex><sitemap><loc>https://example.com/loop.xml</loc></sitemap></sitemapindex>",
    );
    let downloaded = web
        .download(&["example.com"], Some("https://example.com/loop.xml"))
        .unwrap();
    assert!(downloaded.collected.known.is_empty());
    assert_eq!(web.asked.borrow().len(), 1);

    let cancelled = download(
        &["example.com".to_owned()],
        Some("https://example.com/sitemap.xml"),
        &|url| web.get(url),
        &mut |_, _| {},
        &AtomicBool::new(true),
    );
    assert!(matches!(cancelled, Err(Error::Cancelled)));
    assert!(matches!(
        web.download(&["example.com"], Some("example.com/sitemap.xml")),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn redirects_are_followed_only_within_the_site() {
    let web = Web::new()
        .redirect(
            "https://example.com/sitemap.xml",
            "https://www.example.com/sitemap.xml",
        )
        .redirect("https://www.example.com/sitemap.xml", "/real.xml")
        .page(
            "https://www.example.com/real.xml",
            &urlset(&["https://www.example.com/a"]),
        )
        .redirect("https://example.com/away.xml", "https://other.test/x.xml")
        .redirect(
            "https://example.com/round.xml",
            "https://example.com/round.xml",
        );
    let downloaded = web
        .download(&["example.com"], Some("https://example.com/sitemap.xml"))
        .unwrap();
    assert_eq!(paths(&downloaded), vec!["/a"]);

    let error = web
        .download(&["example.com"], Some("https://example.com/away.xml"))
        .unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("redirects to other.test, which is not one of the site's hosts"),
        "{error}"
    );
    assert!(!web.asked.borrow().iter().any(|u| u.contains("other.test")));

    let error = web
        .download(&["example.com"], Some("https://example.com/round.xml"))
        .unwrap_err();
    assert!(error.to_string().ends_with("too many redirects"), "{error}");
}

#[test]
fn looks_in_robots_txt_then_the_usual_places() {
    let robots = "User-agent: *\nDisallow: /private/\n\
                  SITEMAP: https://www.example.com/custom/map.xml\n\
                  Sitemap: https://cdn.other.test/map.xml\n";
    let web = Web::new()
        .page("https://www.example.com/robots.txt", robots)
        .page(
            "https://www.example.com/custom/map.xml",
            &urlset(&["https://www.example.com/a"]),
        );
    let downloaded = web.download(&["www.example.com"], None).unwrap();
    assert_eq!(paths(&downloaded), vec!["/a"]);
    assert_eq!(downloaded.requested, None);
    assert_eq!(
        downloaded.found.as_deref(),
        Some("named in https://www.example.com/robots.txt")
    );
    assert!(downloaded.notes[0].contains("1 sitemap(s) that are not on this site's hosts"));

    // No robots.txt: the usual places, in order, and the one found is not asked for twice.
    let web = Web::new()
        .page("https://example.com/sitemap.xml", "<html>Not found</html>")
        .page(
            "https://example.com/sitemap_index.xml",
            &urlset(&["https://example.com/b"]),
        );
    let downloaded = web.download(&["example.com"], None).unwrap();
    assert_eq!(paths(&downloaded), vec!["/b"]);
    assert_eq!(
        *web.asked.borrow(),
        [
            "https://example.com/robots.txt",
            "https://example.com/sitemap.xml",
            "https://example.com/sitemap_index.xml"
        ]
    );

    let error = Web::new().download(&["example.com"], None).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("found no sitemap for example.com")
    );
    assert!(matches!(
        Web::new().download(&[], None),
        Err(Error::Invalid(_))
    ));

    // A site that does not answer at all reports that, not "no sitemap".
    let hosts = vec!["example.com".to_owned()];
    let error = download(
        &hosts,
        None,
        &|_| Err("connection refused".to_owned()),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "https://example.com/robots.txt: connection refused"
    );
}

fn site(name: &str) -> (TempDataDir, Store) {
    let tmp = TempDataDir::new(name);
    let settings = SiteSettings {
        hosts: vec!["www.example.com".into()],
        ..SiteSettings::default()
    };
    let store = Store::create(&tmp.0, "site", &settings, &OpenOptions::default()).unwrap();
    (tmp, store)
}

fn stored(store: &Store) -> Vec<(String, String, Option<String>)> {
    let mut stmt = store
        .conn
        .prepare("SELECT path, origin || ' ' || coalesce(sitemap, '-'), CAST(lastmod AS VARCHAR) FROM known_urls ORDER BY 1, 2")
        .unwrap();
    stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect()
}

#[test]
fn sitemap_and_import_are_stored_side_by_side() {
    let (tmp, store) = site("known-store");
    assert_eq!(status(&store).unwrap().urls, 0);
    // A site made before the sitemap file was recorded gains the column.
    store
        .conn
        .execute_batch("ALTER TABLE known_urls DROP COLUMN sitemap")
        .unwrap();

    let sitemap = "<urlset>\
        <url><loc>https://www.example.com/a</loc><lastmod>2026-11-01</lastmod></url>\
        <url><loc>https://www.example.com/a</loc><lastmod>2026-11-20</lastmod></url>\
        <url><loc>https://www.example.com/it's</loc><lastmod>soon</lastmod></url>\
        </urlset>";
    let web = Web::new().page("https://www.example.com/sitemap.xml", sitemap);
    let downloaded = web
        .download(
            &["www.example.com"],
            Some("https://www.example.com/sitemap.xml"),
        )
        .unwrap();
    let report = store_sitemap(&store, downloaded).unwrap();
    assert_eq!((report.origin, report.urls), ("sitemap", 2));
    assert_eq!(
        stored(&store),
        vec![
            (
                "/a".to_owned(),
                "sitemap /sitemap.xml".to_owned(),
                Some("2026-11-20 00:00:00".to_owned())
            ),
            ("/it's".to_owned(), "sitemap /sitemap.xml".to_owned(), None),
        ]
    );

    let list = tmp.0.root().join("urls.csv");
    std::fs::write(
        &list,
        "\u{feff}\"Address\",\"Status Code\",\"Title\"\r\n\
         \"https://www.example.com/a\",200,\"A, the first\"\r\n\
         \"https://www.example.com/b?x=1\",200,\"B\"\r\n\
         \"/c/\",200,\"said \"\"C\"\"\"\r\n\
         \"https://elsewhere.test/d\",200,\"D\"\r\n\
         \"nonsense\",200,\"E\"\r\n",
    )
    .unwrap();
    let report = import(&store, &list).unwrap();
    assert_eq!(
        (
            report.origin,
            report.urls,
            report.other_hosts,
            report.invalid
        ),
        ("import", 3, 1, 1)
    );
    assert!(report.notes[0].contains("elsewhere.test"));
    let now = status(&store).unwrap();
    assert_eq!(now.urls, 4);
    assert_eq!(now.sitemap.as_ref().unwrap().urls, 2);
    assert_eq!(
        now.sitemap.unwrap().source.as_deref(),
        Some("https://www.example.com/sitemap.xml")
    );
    assert_eq!(now.import.unwrap().urls, 3);

    // A plain list replaces the last import and leaves the sitemap's URLs.
    let plain = tmp.0.root().join("urls.txt");
    std::fs::write(&plain, "/only/\n\nhttps://www.example.com/a\n").unwrap();
    assert_eq!(import(&store, &plain).unwrap().urls, 2);
    assert_eq!(status(&store).unwrap().urls, 3);

    // A file with nothing usable changes nothing.
    std::fs::write(&plain, "one\ntwo\n").unwrap();
    let error = import(&store, &plain).unwrap_err().to_string();
    assert!(error.contains("left as they were"), "{error}");
    assert!(error.contains("one address or path per line"), "{error}");
    assert_eq!(status(&store).unwrap().urls, 3);

    // A sitemap saved to disk can be imported; an index cannot.
    std::fs::write(&plain, urlset(&["https://www.example.com/saved"])).unwrap();
    assert_eq!(import(&store, &plain).unwrap().urls, 1);
    std::fs::write(&plain, "<sitemapindex></sitemapindex>").unwrap();
    assert!(import(&store, &plain).is_err());
    assert!(matches!(
        import(&store, &tmp.0.root().join("missing.txt")),
        Err(Error::File { .. })
    ));

    assert_eq!(clear(&store).unwrap(), 3);
    assert_eq!(
        status(&store).unwrap(),
        KnownStatus {
            urls: 0,
            sitemap: None,
            import: None,
            refresh: true
        }
    );
}

#[test]
fn fetch_opens_the_site_only_to_store() {
    let (tmp, store) = site("known-fetch");
    drop(store);
    let web = Web::new()
        .page(
            "https://www.example.com/robots.txt",
            "Sitemap: https://www.example.com/map.xml",
        )
        .page(
            "https://www.example.com/map.xml",
            &urlset(&["https://www.example.com/x", "https://www.example.com/y"]),
        );
    let mut asked = Vec::new();
    let report = fetch_sitemap(
        &tmp.0,
        "site",
        &OpenOptions::default(),
        None,
        &|url| web.get(url),
        &mut |url, _| asked.push(url.to_owned()),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(report.urls, 2);
    assert_eq!(report.status.urls, 2);
    assert_eq!(asked.len(), 2);

    // A failed fetch keeps what was there.
    let error = fetch_sitemap(
        &tmp.0,
        "site",
        &OpenOptions::default(),
        Some("https://www.example.com/nope.xml"),
        &|url| web.get(url),
        &mut |_, _| {},
        &AtomicBool::new(false),
    );
    assert!(error.is_err());
    let store = Store::open(&tmp.0, "site", Mode::ReadOnly, &OpenOptions::default()).unwrap();
    assert_eq!(status(&store).unwrap().urls, 2);
}

fn fetch_from(tmp: &TempDataDir, web: &Web, url: Option<&str>) -> Result<KnownReport> {
    fetch_sitemap(
        &tmp.0,
        "site",
        &OpenOptions::default(),
        url,
        &|url| web.get(url),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
}

fn open(tmp: &TempDataDir, mode: Mode) -> Store {
    Store::open(&tmp.0, "site", mode, &OpenOptions::default()).unwrap()
}

#[test]
fn history_records_what_came_and_went() {
    let (tmp, store) = site("known-history");
    // A site made before any of this was recorded gains it at the first fetch.
    store
        .conn
        .execute_batch(
            "ALTER TABLE known_urls DROP COLUMN first_seen;
             DROP TABLE known_fetches; DROP TABLE known_changes;",
        )
        .unwrap();
    let before = crate::report::run(&store, "sitemap-changes", &Default::default()).unwrap();
    assert!(before.tables.iter().all(|t| t.rows.is_empty()));
    assert!(before.notes[0].starts_with("No sitemap fetch has been recorded"));
    drop(store);

    let map = "https://www.example.com/sitemap.xml";
    let page = |path: &str| format!("https://www.example.com{path}");
    let first = Web::new().page(map, &urlset(&[&page("/a"), &page("/b")]));
    let report = fetch_from(&tmp, &first, Some(map)).unwrap();
    // The first list is where the record starts, not two additions.
    assert_eq!((report.urls, report.added, report.removed), (2, None, None));

    let second = Web::new().page(map, &urlset(&[&page("/b"), &page("/c?x=1")]));
    let report = fetch_from(&tmp, &second, Some(map)).unwrap();
    assert_eq!(
        (report.urls, report.added, report.removed),
        (2, Some(1), Some(1))
    );
    let report = fetch_from(&tmp, &second, Some(map)).unwrap();
    assert_eq!((report.added, report.removed), (Some(0), Some(0)));

    let store = open(&tmp, Mode::ReadOnly);
    let count = |sql: &str| -> i64 { store.conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(count("SELECT count(*) FROM known_fetches"), 3);
    // What stayed keeps the day it was first seen.
    assert_eq!(
        count(
            "SELECT count(*) FROM known_urls b, known_urls c
             WHERE b.path = '/b' AND c.path = '/c?x=1' AND b.first_seen <= c.first_seen
               AND b.added_at >= c.first_seen"
        ),
        1
    );
    let result = crate::report::run(&store, "sitemap-changes", &Default::default()).unwrap();
    let changes = result.tables.iter().find(|t| t.name == "changes").unwrap();
    let listed: Vec<(String, String, serde_json::Value)> = changes
        .rows
        .iter()
        .map(|row| {
            (
                row[1].as_str().unwrap().to_owned(),
                row[2].as_str().unwrap().to_owned(),
                row[3].clone(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        vec![
            (
                "added".to_owned(),
                "/c".to_owned(),
                serde_json::json!("x=1")
            ),
            (
                "removed".to_owned(),
                "/a".to_owned(),
                serde_json::Value::Null
            ),
        ]
    );
    assert_eq!(changes.rows[0][4], "/sitemap.xml");
    assert_eq!(changes.totals["added"], 1);
    assert_eq!(changes.totals["removed"], 1);
    let fetches = result.tables.iter().find(|t| t.name == "fetches").unwrap();
    assert_eq!(fetches.rows.len(), 3);
    drop(store);

    let store = open(&tmp, Mode::ReadWrite);
    clear(&store).unwrap();
    let after = crate::report::run(&store, "sitemap-changes", &Default::default()).unwrap();
    assert!(after.tables.iter().all(|t| t.rows.is_empty()));
}

#[test]
fn a_sitemap_over_a_day_old_is_fetched_again() {
    let (tmp, store) = site("known-refresh");
    drop(store);
    let map = "https://www.example.com/custom.xml";
    let web = Web::new().page(map, &urlset(&["https://www.example.com/a"]));
    let refresh = || {
        refresh_if_stale(
            &tmp.0,
            "site",
            &OpenOptions::default(),
            &|url| web.get(url),
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .unwrap()
    };
    let asked = || web.asked.borrow().len();
    // Pretends the stored sitemap was fetched this long ago.
    let age = |hours: i64| {
        let store = open(&tmp, Mode::ReadWrite);
        let mut record = origin_status(&store, SITEMAP).unwrap().unwrap();
        record.at = (Utc::now() - chrono::Duration::hours(hours))
            .to_rfc3339_opts(SecondsFormat::Secs, true);
        store
            .set_meta(&meta_key(SITEMAP), &serde_json::to_string(&record).unwrap())
            .unwrap();
    };

    // Nothing is fetched for a site whose sitemap was never asked for.
    assert!(refresh().is_none());
    assert_eq!(asked(), 0);

    fetch_from(&tmp, &web, Some(map)).unwrap();
    assert_eq!(asked(), 1);
    // Fresh: left alone.
    assert!(refresh().is_none());
    age(23);
    assert!(refresh().is_none());
    assert_eq!(asked(), 1);

    // Stale: fetched again, from the address given last time.
    age(25);
    let report = refresh().expect("a stale sitemap is fetched");
    assert_eq!((report.urls, report.added), (1, Some(0)));
    assert_eq!(asked(), 2);
    assert!(refresh().is_none());

    // Switched off for the site: left alone however old.
    age(24 * 30);
    let off = set_refresh(&open(&tmp, Mode::ReadWrite), false).unwrap();
    assert!(!off.refresh);
    assert!(refresh().is_none());
    assert_eq!(asked(), 2);
    assert!(
        set_refresh(&open(&tmp, Mode::ReadWrite), true)
            .unwrap()
            .refresh
    );
    assert!(refresh().is_some());
}
