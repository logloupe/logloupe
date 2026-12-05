//! Known URLs (spec 6.4): the pages a site means to have, from its sitemap or
//! an imported list, for the uncrawled and orphan reports to compare with
//! what crawlers fetched.
//!
//! A sitemap is fetched over HTTP, and only when the user asks. What comes
//! back is untrusted: it is parsed by hand with no entity or DTD expansion,
//! every size and count is capped, and a sitemap can only send the fetch to
//! the site's own hosts. Stored values go in through the appender.

use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use duckdb::params;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::store::{DataDir, Mode, OpenOptions, Store};

/// Sent with every sitemap and robots.txt request, so the site's own log
/// shows what the request was.
pub const USER_AGENT: &str = concat!(
    "Logloupe/",
    env!("CARGO_PKG_VERSION"),
    " (+https://logloupe.com)"
);

/// The sitemap protocol allows 50 MB per file before compression.
const MAX_BODY_BYTES: u64 = 64 << 20;
/// A gzip file may not expand beyond this.
const MAX_TEXT_BYTES: u64 = 256 << 20;
const MAX_SITEMAPS: usize = 1_000;
const MAX_URLS: usize = 5_000_000;
const MAX_REDIRECTS: usize = 5;
/// The protocol has one level of index; a little more is tolerated.
const MAX_DEPTH: usize = 3;
/// Tried in this order when robots.txt names no sitemap.
const USUAL_PLACES: [&str; 3] = ["/sitemap.xml", "/sitemap_index.xml", "/wp-sitemap.xml"];
/// Header names that mark the URL column of an imported CSV file.
const URL_COLUMNS: [&str; 7] = ["url", "address", "loc", "path", "page", "page url", "link"];

const SITEMAP: &str = "sitemap";
const IMPORT: &str = "import";

/// One HTTP answer, redirects not followed.
#[derive(Debug, Clone, Default)]
pub struct Response {
    pub status: u16,
    /// The `Location` header of a redirect.
    pub location: Option<String>,
    /// Empty unless the status is a success.
    pub body: Vec<u8>,
}

/// Makes one GET request. An `Err` is a failure to get any answer at all.
pub type Get<'a> = dyn Fn(&str) -> std::result::Result<Response, String> + 'a;

/// The real `Get`: one request with an identifying user agent. Redirects are
/// returned, not followed, so that the caller decides where a fetch may go.
pub fn http_get(url: &str) -> std::result::Result<Response, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(USER_AGENT)
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = if (200..300).contains(&status) {
        response
            .body_mut()
            .with_config()
            .limit(MAX_BODY_BYTES)
            .read_to_vec()
            .map_err(|e| e.to_string())?
    } else {
        Vec::new()
    };
    Ok(Response {
        status,
        location,
        body,
    })
}

struct Url {
    scheme: &'static str,
    /// Lowercase, with any port.
    authority: String,
    /// Lowercase, without the port.
    host: String,
    /// Path and query, as a log would record them.
    target: String,
}

impl Url {
    fn origin(&self) -> String {
        format!("{}://{}", self.scheme, self.authority)
    }

    fn full(&self) -> String {
        format!("{}{}", self.origin(), self.target)
    }
}

fn strip_prefix_ignoring_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// Splits an absolute http or https URL. `None` for anything else, and for a
/// URL that carries a user name, which no sitemap entry has a use for.
fn parse_url(text: &str) -> Option<Url> {
    let text = text.trim();
    let (scheme, rest) = if let Some(rest) = strip_prefix_ignoring_case(text, "https://") {
        ("https", rest)
    } else {
        ("http", strip_prefix_ignoring_case(text, "http://")?)
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest[..end].to_ascii_lowercase();
    let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b':');
    if authority.is_empty() || !authority.bytes().all(allowed) {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        Some(_) => return None,
        None => &authority,
    };
    if host.is_empty() || host.contains(':') {
        return None;
    }
    Some(Url {
        scheme,
        host: host.to_owned(),
        target: normalise_target(&rest[end..]),
        authority,
    })
}

/// A path and query as an access log records them: no fragment, never empty,
/// no empty query, and anything a browser would percent-encode before
/// sending (spaces, control characters, bytes outside ASCII) encoded.
/// Existing escapes are left exactly as written.
fn normalise_target(raw: &str) -> String {
    let raw = raw.split('#').next().unwrap_or("").trim();
    let raw = raw.strip_suffix('?').unwrap_or(raw);
    let mut out = String::with_capacity(raw.len() + 1);
    if !raw.starts_with('/') {
        out.push('/');
    }
    for byte in raw.bytes() {
        if byte.is_ascii_graphic() && !matches!(byte, b'"' | b'<' | b'>' | b'\\' | b'^' | b'`') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn bare(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

/// True when `host` is one of `hosts`, treating `www.` as the same site.
fn same_site(host: &str, hosts: &[String]) -> bool {
    hosts
        .iter()
        .any(|own| bare(&own.to_ascii_lowercase()) == bare(host))
}

/// Where a redirect points, given the URL that answered with it.
fn resolve(base: &Url, location: &str) -> Option<Url> {
    let location = location.trim();
    if let Some(rest) = location.strip_prefix("//") {
        parse_url(&format!("{}://{rest}", base.scheme))
    } else if location.starts_with('/') {
        parse_url(&format!("{}{location}", base.origin()))
    } else {
        parse_url(location)
    }
}

/// Why a URL could not be read.
enum Failure {
    /// No answer: DNS, connection, TLS or a timeout.
    Transport(String),
    Status(u16),
    Other(String),
}

impl Failure {
    fn message(&self) -> String {
        match self {
            Failure::Transport(message) | Failure::Other(message) => message.clone(),
            Failure::Status(403) => {
                "the server answered 403 (forbidden). A firewall may be refusing requests it does \
                 not recognise; download the sitemap in a browser and import the file instead"
                    .to_owned()
            }
            Failure::Status(status) => format!("the server answered {status}"),
        }
    }

    fn at(self, url: &str) -> Error {
        Error::Http {
            url: url.to_owned(),
            message: self.message(),
        }
    }
}

/// Fetches a URL, following redirects only to hosts in `allowed`.
fn fetch(url: &str, allowed: &[String], get: &Get<'_>) -> std::result::Result<Vec<u8>, Failure> {
    let mut current = parse_url(url).ok_or_else(|| Failure::Other("not a web address".into()))?;
    for _ in 0..=MAX_REDIRECTS {
        let response = get(&current.full()).map_err(Failure::Transport)?;
        match response.status {
            200..=299 => return Ok(response.body),
            301 | 302 | 303 | 307 | 308 => {
                let location = response.location.unwrap_or_default();
                let next = resolve(&current, &location).ok_or_else(|| {
                    Failure::Other(format!(
                        "redirects to something that is not a web address ({})",
                        printable(&location)
                    ))
                })?;
                if !same_site(&next.host, allowed) {
                    return Err(Failure::Other(format!(
                        "redirects to {}, which is not one of the site's hosts",
                        next.host
                    )));
                }
                current = next;
            }
            status => return Err(Failure::Status(status)),
        }
    }
    Err(Failure::Other("too many redirects".into()))
}

/// Text from a server, made safe to show: no control characters, not long.
fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(200).collect()
}

/// Bytes as text, unpacked first if they are gzip.
fn decode(bytes: &[u8]) -> std::result::Result<String, String> {
    let text = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut unpacked = Vec::new();
        flate2::read::MultiGzDecoder::new(bytes)
            .take(MAX_TEXT_BYTES + 1)
            .read_to_end(&mut unpacked)
            .map_err(|e| format!("not a readable gzip file ({e})"))?;
        if unpacked.len() as u64 > MAX_TEXT_BYTES {
            return Err("too large once unpacked".into());
        }
        String::from_utf8_lossy(&unpacked).into_owned()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    Ok(text)
}

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    loc: String,
    lastmod: Option<String>,
}

#[derive(Debug, PartialEq)]
enum Parsed {
    /// A sitemap: pages.
    Urls(Vec<Entry>),
    /// A sitemap index: other sitemaps.
    Index(Vec<String>),
}

/// The five predefined entities and numeric references. Nothing else is
/// expanded: a sitemap's own entity declarations are never read.
fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let replaced = rest[1..]
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| {
                let name = &rest[1..=end];
                let ch = match name {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => {
                        let code = match name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                            Some(hex) => u32::from_str_radix(hex, 16).ok(),
                            None => name.strip_prefix('#').and_then(|n| n.parse().ok()),
                        };
                        code.and_then(char::from_u32)
                    }
                };
                ch.map(|ch| (ch, end + 2))
            });
        match replaced {
            Some((ch, used)) => {
                out.push(ch);
                rest = &rest[used..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn split_name(name: &str) -> (&str, &str) {
    name.split_once(':').unwrap_or(("", name))
}

/// Reads a sitemap or a sitemap index. Only `<loc>` and `<lastmod>` directly
/// inside a `<url>` or `<sitemap>` entry count, so the image and video
/// addresses some sitemaps carry are not mistaken for pages.
fn parse_xml(text: &str) -> std::result::Result<Parsed, String> {
    let mut stack: Vec<&str> = Vec::new();
    let mut root = "";
    let mut entries: Vec<Entry> = Vec::new();
    let mut loc = String::new();
    let mut lastmod = String::new();
    // Which of the two is being read, if either.
    let mut reading: Option<bool> = None;
    let mut rest = text;

    while let Some(open) = rest.find('<') {
        if let Some(is_loc) = reading {
            let target = if is_loc { &mut loc } else { &mut lastmod };
            target.push_str(&unescape(&rest[..open]));
        }
        rest = &rest[open..];
        let skip_past = |rest: &'_ str, end: &str| match rest.find(end) {
            Some(at) => Ok(at + end.len()),
            None => Err("the file ends part-way through".to_owned()),
        };
        if rest.starts_with("<!--") {
            rest = &rest[skip_past(rest, "-->")?..];
        } else if let Some(data) = rest.strip_prefix("<![CDATA[") {
            let end = data.find("]]>").ok_or("the file ends part-way through")?;
            if let Some(is_loc) = reading {
                let target = if is_loc { &mut loc } else { &mut lastmod };
                target.push_str(&data[..end]);
            }
            rest = &data[end + 3..];
        } else if rest.starts_with("<?") {
            rest = &rest[skip_past(rest, "?>")?..];
        } else if rest.starts_with("<!") {
            rest = &rest[skip_past(rest, ">")?..];
        } else if let Some(closing) = rest.strip_prefix("</") {
            let end = closing.find('>').ok_or("the file ends part-way through")?;
            let name = closing[..end].trim();
            if let Some(at) = stack.iter().rposition(|open| *open == name) {
                stack.truncate(at);
            }
            reading = None;
            let (_, local) = split_name(name);
            if stack.len() == 1 && (local == "url" || local == "sitemap") {
                let address = loc.trim();
                if !address.is_empty() {
                    if entries.len() >= MAX_URLS {
                        return Err(format!("more than {MAX_URLS} entries"));
                    }
                    entries.push(Entry {
                        loc: address.to_owned(),
                        lastmod: Some(lastmod.trim().to_owned()).filter(|m| !m.is_empty()),
                    });
                }
                loc.clear();
                lastmod.clear();
            }
            rest = &closing[end + 1..];
        } else {
            // A start tag. A `>` inside a quoted attribute would end it early;
            // the elements read here have no attributes that could hold one.
            let end = rest.find('>').ok_or("the file ends part-way through")?;
            let inner = &rest[1..end];
            let empty = inner.ends_with('/');
            let name = inner
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            let (prefix, local) = split_name(name);
            if stack.is_empty() && root.is_empty() {
                if local != "urlset" && local != "sitemapindex" {
                    return Err(format!(
                        "not a sitemap: it starts with <{}>",
                        printable(name)
                    ));
                }
                root = local;
            }
            if !empty {
                // An entry's own fields share its namespace prefix.
                let in_entry = stack.len() == 2
                    && matches!(split_name(stack[1]), (p, "url" | "sitemap") if p == prefix);
                reading = match local {
                    "loc" if in_entry => Some(true),
                    "lastmod" if in_entry => Some(false),
                    _ => None,
                };
                stack.push(name);
            }
            rest = &rest[end + 1..];
        }
    }

    if !stack.is_empty() {
        return Err("the file ends part-way through".to_owned());
    }
    match root {
        "urlset" => Ok(Parsed::Urls(entries)),
        "sitemapindex" => Ok(Parsed::Index(
            entries.into_iter().map(|entry| entry.loc).collect(),
        )),
        _ => Err("not a sitemap: it has no <urlset> or <sitemapindex>".to_owned()),
    }
}

/// Reads what a sitemap address returned: XML, or the plain-text form with
/// one address per line.
fn parse_sitemap(bytes: &[u8]) -> std::result::Result<Parsed, String> {
    let text = decode(bytes)?;
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if text.starts_with('<') {
        return parse_xml(text);
    }
    let entries: Vec<Entry> = text
        .lines()
        .map(str::trim)
        .filter(|line| parse_url(line).is_some())
        .map(|line| Entry {
            loc: line.to_owned(),
            lastmod: None,
        })
        .collect();
    if entries.is_empty() {
        return Err("neither a sitemap nor a list of addresses".to_owned());
    }
    Ok(Parsed::Urls(entries))
}

/// A sitemap's `lastmod` (a W3C date or date and time) as a UTC timestamp
/// DuckDB reads. `None` when it is not one.
fn parse_lastmod(text: &str) -> Option<String> {
    let text = text.trim();
    let zulu;
    let text = match text.strip_suffix(['Z', 'z']) {
        Some(head) => {
            zulu = format!("{head}+00:00");
            zulu.as_str()
        }
        None => text,
    };
    let utc = if let Ok(stamp) = DateTime::parse_from_rfc3339(text) {
        stamp.naive_utc()
    } else if let Ok(stamp) = DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M%:z") {
        stamp.naive_utc()
    } else if let Ok(stamp) = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S") {
        stamp
    } else {
        text.parse::<NaiveDate>().ok()?.and_hms_opt(0, 0, 0)?
    };
    Some(utc.format("%Y-%m-%d %H:%M:%S").to_string())
}

/// One sitemap that was read, and how many pages of the site it listed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SitemapRead {
    pub url: String,
    pub urls: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct Known {
    path: String,
    lastmod: Option<String>,
    /// The sitemap file that listed it, as a path on the site.
    sitemap: Option<String>,
}

/// Addresses read from somewhere, sorted into the site's own and the rest.
#[derive(Debug, Default)]
struct Collected {
    known: Vec<Known>,
    /// Addresses on a host that is not one of the site's.
    other_hosts: u64,
    /// A few of those hosts, for the message.
    other_host_names: Vec<String>,
    /// Entries that are not a web address or a path.
    invalid: u64,
}

impl Collected {
    /// Adds an absolute URL, or with `paths` a bare path starting with `/`.
    fn add(
        &mut self,
        text: &str,
        lastmod: Option<&str>,
        sitemap: Option<&str>,
        hosts: &[String],
        paths: bool,
    ) -> bool {
        let text = text.trim();
        let path = if paths && text.starts_with('/') && !text.starts_with("//") {
            normalise_target(text)
        } else {
            match parse_url(text) {
                None => {
                    self.invalid += 1;
                    return false;
                }
                Some(url) if !same_site(&url.host, hosts) => {
                    self.other_hosts += 1;
                    if self.other_host_names.len() < 3 && !self.other_host_names.contains(&url.host)
                    {
                        self.other_host_names.push(url.host);
                    }
                    return false;
                }
                Some(url) => url.target,
            }
        };
        self.known.push(Known {
            path,
            lastmod: lastmod.and_then(parse_lastmod),
            sitemap: sitemap.map(str::to_owned),
        });
        true
    }

    fn notes(&self, hosts: &[String]) -> Vec<String> {
        let mut notes = Vec::new();
        if self.other_hosts > 0 {
            notes.push(format!(
                "{} address(es) are on other hosts ({}) and were left out. This site's hosts are: {}. \
                 If one of those is this site too, add it to the site's hosts and try again.",
                self.other_hosts,
                self.other_host_names.join(", "),
                hosts.join(", ")
            ));
        }
        if self.invalid > 0 {
            notes.push(format!(
                "{} entry(ies) were not a web address and were left out.",
                self.invalid
            ));
        }
        notes
    }
}

/// What a sitemap fetch brought back, before anything is stored.
#[derive(Debug)]
pub struct Downloaded {
    /// The address asked for, or `None` when the sitemap was looked for.
    requested: Option<String>,
    /// How it was found when it was looked for.
    found: Option<String>,
    sitemaps: Vec<SitemapRead>,
    collected: Collected,
    notes: Vec<String>,
}

/// Called before each request with the address and how many came before it.
pub type Progress<'a> = dyn FnMut(&str, usize) + 'a;

/// The `Sitemap:` lines of a robots.txt.
fn robots_sitemaps(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let (field, value) = line.split_once(':')?;
            field
                .trim()
                .eq_ignore_ascii_case("sitemap")
                .then(|| value.trim().to_owned())
        })
        .filter(|value| !value.is_empty())
        .collect()
}

struct Start {
    urls: Vec<String>,
    found: String,
    /// A sitemap already downloaded while looking, so it is not asked for twice.
    fetched: Option<(String, Vec<u8>)>,
    notes: Vec<String>,
}

/// Looks for the site's sitemap: the `Sitemap:` lines of robots.txt first,
/// then the usual places.
fn discover(hosts: &[String], get: &Get<'_>, progress: &mut Progress<'_>) -> Result<Start> {
    let mut requests = 0;
    let mut unreachable = None;
    for host in hosts {
        let Some(base) = parse_url(&format!("https://{host}/")) else {
            continue;
        };
        let robots = format!("{}/robots.txt", base.origin());
        progress(&robots, requests);
        requests += 1;
        let mut notes = Vec::new();
        match fetch(&robots, hosts, get) {
            Ok(body) => {
                let text = decode(&body).unwrap_or_default();
                let (own, other): (Vec<String>, Vec<String>) = robots_sitemaps(&text)
                    .into_iter()
                    .partition(|line| parse_url(line).is_some_and(|u| same_site(&u.host, hosts)));
                if !other.is_empty() {
                    notes.push(format!(
                        "robots.txt also names {} sitemap(s) that are not on this site's hosts; they were not read.",
                        other.len()
                    ));
                }
                if !own.is_empty() {
                    return Ok(Start {
                        urls: own,
                        found: format!("named in {robots}"),
                        fetched: None,
                        notes,
                    });
                }
            }
            // No answer at all: the usual places on this host will not answer either.
            Err(Failure::Transport(message)) => {
                unreachable = Some(Error::Http {
                    url: robots,
                    message,
                });
                continue;
            }
            Err(_) => {}
        }
        for place in USUAL_PLACES {
            let url = format!("{}{place}", base.origin());
            progress(&url, requests);
            requests += 1;
            if let Ok(body) = fetch(&url, hosts, get)
                && parse_sitemap(&body).is_ok()
            {
                return Ok(Start {
                    urls: vec![url.clone()],
                    found: "at one of the usual addresses".to_owned(),
                    fetched: Some((url, body)),
                    notes,
                });
            }
        }
    }
    Err(unreachable.unwrap_or_else(|| {
        Error::invalid(format!(
            "found no sitemap for {}: robots.txt names none, and there is none at {}. \
             Give the sitemap's address, or import a list of URLs.",
            hosts.join(", "),
            USUAL_PLACES.join(", ")
        ))
    }))
}

/// Downloads a site's sitemap, following sitemap index files, and returns
/// its pages. With no `url`, looks for the sitemap first. Touches no site
/// database.
///
/// It is all or nothing: if any sitemap cannot be read the whole fetch
/// fails, because a list with a part missing would report that part's pages
/// as orphans.
pub fn download(
    hosts: &[String],
    url: Option<&str>,
    get: &Get<'_>,
    progress: &mut Progress<'_>,
    cancel: &AtomicBool,
) -> Result<Downloaded> {
    let mut allowed = hosts.to_vec();
    let mut notes = Vec::new();
    let mut fetched = None;
    let (requested, found, start) = match url.map(str::trim).filter(|u| !u.is_empty()) {
        Some(url) => {
            let parsed = parse_url(url).ok_or_else(|| {
                Error::invalid(format!(
                    "'{}' is not a sitemap address: it must start with https:// or http://",
                    printable(url)
                ))
            })?;
            // The user named this host, so the fetch may go there.
            allowed.push(parsed.host.clone());
            (Some(parsed.full()), None, vec![parsed.full()])
        }
        None => {
            if hosts.is_empty() {
                return Err(Error::invalid(
                    "this site has no hosts set, so there is nowhere to look for a sitemap. Give the sitemap's address.",
                ));
            }
            let start = discover(hosts, get, progress)?;
            notes.extend(start.notes);
            fetched = start.fetched;
            (None, Some(start.found), start.urls)
        }
    };

    let mut queue: VecDeque<(String, usize)> = start.into_iter().map(|u| (u, 1)).collect();
    let mut seen: HashSet<String> = queue.iter().map(|(u, _)| u.clone()).collect();
    let mut sitemaps = Vec::new();
    let mut collected = Collected::default();
    let mut elsewhere = 0u64;

    while let Some((url, depth)) = queue.pop_front() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if sitemaps.len() >= MAX_SITEMAPS {
            return Err(Error::invalid(format!(
                "the sitemap lists more than {MAX_SITEMAPS} sitemap files; stopped"
            )));
        }
        let body = match fetched.take_if(|(at, _)| *at == url) {
            Some((_, body)) => body,
            None => {
                progress(&url, sitemaps.len());
                fetch(&url, &allowed, get).map_err(|failure| failure.at(&url))?
            }
        };
        let parsed = parse_sitemap(&body).map_err(|message| Error::Http {
            url: url.clone(),
            message,
        })?;
        match parsed {
            Parsed::Urls(entries) => {
                let mut urls = 0;
                // Which file listed each page, so the reports can say which
                // part of the site is being passed over.
                let file = parse_url(&url).map(|parsed| parsed.target);
                for entry in &entries {
                    let lastmod = entry.lastmod.as_deref();
                    if collected.add(&entry.loc, lastmod, file.as_deref(), hosts, false) {
                        urls += 1;
                    }
                }
                if collected.known.len() > MAX_URLS {
                    return Err(Error::invalid(format!(
                        "the sitemap lists more than {MAX_URLS} pages; stopped"
                    )));
                }
                sitemaps.push(SitemapRead { url, urls });
            }
            Parsed::Index(children) => {
                sitemaps.push(SitemapRead { url, urls: 0 });
                for child in children {
                    match parse_url(&child) {
                        Some(parsed) if same_site(&parsed.host, &allowed) => {
                            let child = parsed.full();
                            if depth >= MAX_DEPTH {
                                return Err(Error::invalid(
                                    "the sitemap index files are nested too deeply; stopped",
                                ));
                            }
                            if seen.insert(child.clone()) {
                                queue.push_back((child, depth + 1));
                            }
                        }
                        _ => elsewhere += 1,
                    }
                }
            }
        }
    }
    if elsewhere > 0 {
        notes.push(format!(
            "{elsewhere} sitemap(s) listed in an index are not on this site's hosts; they were not read."
        ));
    }
    Ok(Downloaded {
        requested,
        found,
        sitemaps,
        collected,
        notes,
    })
}

/// What is remembered about one origin's list, in the `meta` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OriginStatus {
    /// URLs stored from this origin.
    pub urls: u64,
    /// When the list was stored (UTC).
    pub at: String,
    /// The sitemap address asked for, or the imported file. `None` when the
    /// sitemap was looked for.
    pub source: Option<String>,
    /// How the sitemap was found when it was looked for.
    pub found: Option<String>,
    /// Every sitemap file read.
    pub sitemaps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KnownStatus {
    /// Distinct known URLs, from either origin.
    pub urls: u64,
    pub sitemap: Option<OriginStatus>,
    pub import: Option<OriginStatus>,
    /// Fetch the sitemap again before an ingest or a log fetch when the
    /// stored one is more than a day old, as the bot IP ranges are.
    pub refresh: bool,
}

/// The result of a sitemap fetch or an import.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KnownReport {
    /// `sitemap` or `import`.
    pub origin: &'static str,
    /// URLs stored from this origin, after removing repeats.
    pub urls: u64,
    /// URLs that were not in this origin's last list. `None` the first time,
    /// when there is nothing to compare with.
    pub added: Option<u64>,
    /// URLs that were in the last list and are gone.
    pub removed: Option<u64>,
    pub sitemaps: Vec<SitemapRead>,
    pub other_hosts: u64,
    pub invalid: u64,
    pub notes: Vec<String>,
    pub status: KnownStatus,
}

fn meta_key(origin: &str) -> String {
    format!("known_{origin}")
}

fn origin_status(store: &Store, origin: &str) -> Result<Option<OriginStatus>> {
    Ok(store
        .meta(&meta_key(origin))?
        .and_then(|json| serde_json::from_str(&json).ok()))
}

const REFRESH_KEY: &str = "known_refresh";

/// Switches on or off fetching the sitemap again before an ingest or a log
/// fetch. On unless switched off; it only ever applies to a site whose
/// sitemap has been fetched once by hand.
pub fn set_refresh(store: &Store, on: bool) -> Result<KnownStatus> {
    store.set_meta(REFRESH_KEY, if on { "true" } else { "false" })?;
    status(store)
}

/// What is known for a site, and where it came from.
pub fn status(store: &Store) -> Result<KnownStatus> {
    let urls: i64 =
        store
            .conn
            .query_row("SELECT count(DISTINCT path) FROM known_urls", [], |row| {
                row.get(0)
            })?;
    Ok(KnownStatus {
        urls: urls as u64,
        sitemap: origin_status(store, SITEMAP)?,
        import: origin_status(store, IMPORT)?,
        refresh: store.meta(REFRESH_KEY)?.is_none_or(|v| v != "false"),
    })
}

/// What sites made before these existed lack: the sitemap file and first
/// sighting of each URL, and the record of fetches and of what each changed.
/// New sites have them from the start (`store::SCHEMA`).
const HISTORY: &str = "
    ALTER TABLE known_urls ADD COLUMN IF NOT EXISTS sitemap VARCHAR;
    ALTER TABLE known_urls ADD COLUMN IF NOT EXISTS first_seen TIMESTAMP;
    CREATE TABLE IF NOT EXISTS known_fetches (
      seen_at TIMESTAMP, origin VARCHAR, urls UBIGINT, added UBIGINT, removed UBIGINT);
    CREATE TABLE IF NOT EXISTS known_changes (
      seen_at TIMESTAMP, origin VARCHAR, change VARCHAR, path VARCHAR, sitemap VARCHAR, lastmod TIMESTAMP);";

/// Replaces one origin's list, recording which URLs came and went since its
/// last one. The other origin's list is untouched.
fn replace(
    store: &Store,
    origin: &'static str,
    collected: Collected,
    hosts: &[String],
    mut record: OriginStatus,
    sitemaps: Vec<SitemapRead>,
    mut notes: Vec<String>,
) -> Result<KnownReport> {
    notes.extend(collected.notes(hosts));
    if collected.known.is_empty() {
        return Err(Error::invalid(format!(
            "found no URLs for this site, so the known URLs were left as they were. {}",
            notes.join(" ")
        )));
    }
    let conn = &store.conn;
    let now = Utc::now();
    // Neither is text from outside: a constant and the clock.
    let at = format!("TIMESTAMP '{}'", now.format("%Y-%m-%d %H:%M:%S"));
    let mine = format!("origin = '{origin}'");
    conn.execute_batch(&format!(
        "{HISTORY}
         CREATE OR REPLACE TEMP TABLE loga_known_in (path VARCHAR, lastmod VARCHAR, sitemap VARCHAR);
         BEGIN TRANSACTION"
    ))?;
    let result = (|| -> Result<(u64, Option<(u64, u64)>)> {
        {
            let mut appender = conn.appender("loga_known_in")?;
            for known in &collected.known {
                appender.append_row(params![known.path, known.lastmod, known.sitemap])?;
            }
            appender.flush()?;
        }
        conn.execute_batch(&format!(
            "CREATE OR REPLACE TEMP TABLE loga_known_new AS
             SELECT path, max(TRY_CAST(lastmod AS TIMESTAMP)) AS lastmod, min(sitemap) AS sitemap
             FROM loga_known_in GROUP BY path;
             CREATE OR REPLACE TEMP TABLE loga_known_old AS
             SELECT path, sitemap, lastmod, coalesce(first_seen, added_at) AS first_seen
             FROM known_urls WHERE {mine}"
        ))?;
        // The first list has nothing to be compared with: it is where the
        // record starts, not thousands of additions.
        let first: bool = conn.query_row(
            &format!("SELECT count(*) = 0 FROM known_fetches WHERE {mine}"),
            [],
            |row| row.get(0),
        )?;
        let changes = if first {
            None
        } else {
            let added = conn.execute(
                &format!(
                    "INSERT INTO known_changes
                     SELECT {at}, '{origin}', 'added', n.path, n.sitemap, n.lastmod
                     FROM loga_known_new n ANTI JOIN loga_known_old o USING (path)"
                ),
                [],
            )? as u64;
            let removed = conn.execute(
                &format!(
                    "INSERT INTO known_changes
                     SELECT {at}, '{origin}', 'removed', o.path, o.sitemap, o.lastmod
                     FROM loga_known_old o ANTI JOIN loga_known_new n USING (path)"
                ),
                [],
            )? as u64;
            Some((added, removed))
        };
        conn.execute(&format!("DELETE FROM known_urls WHERE {mine}"), [])?;
        let stored = conn.execute(
            &format!(
                "INSERT INTO known_urls (path, origin, lastmod, added_at, sitemap, first_seen)
                 SELECT n.path, '{origin}', n.lastmod, {at}, n.sitemap, coalesce(o.first_seen, {at})
                 FROM loga_known_new n LEFT JOIN loga_known_old o USING (path)"
            ),
            [],
        )? as u64;
        let (added, removed) = changes.unwrap_or((0, 0));
        conn.execute(
            &format!(
                "INSERT INTO known_fetches VALUES ({at}, '{origin}', {stored}, {added}, {removed})"
            ),
            [],
        )?;
        record.urls = stored;
        record.at = now.to_rfc3339_opts(SecondsFormat::Secs, true);
        store.set_meta(
            &meta_key(origin),
            &serde_json::to_string(&record).expect("a status serialises"),
        )?;
        Ok((stored, changes))
    })();
    conn.execute_batch(&format!(
        "{}; DROP TABLE IF EXISTS loga_known_in; DROP TABLE IF EXISTS loga_known_new;
         DROP TABLE IF EXISTS loga_known_old",
        if result.is_ok() { "COMMIT" } else { "ROLLBACK" }
    ))?;
    let (urls, changes) = result?;
    Ok(KnownReport {
        origin,
        urls,
        added: changes.map(|(added, _)| added),
        removed: changes.map(|(_, removed)| removed),
        sitemaps,
        other_hosts: collected.other_hosts,
        invalid: collected.invalid,
        notes,
        status: status(store)?,
    })
}

/// Stores a downloaded sitemap as the site's sitemap URLs, replacing the
/// ones from the last fetch.
pub fn store_sitemap(store: &Store, downloaded: Downloaded) -> Result<KnownReport> {
    let hosts = store.settings()?.hosts;
    let record = OriginStatus {
        urls: 0,
        at: String::new(),
        source: downloaded.requested,
        found: downloaded.found,
        sitemaps: downloaded.sitemaps.iter().map(|s| s.url.clone()).collect(),
    };
    replace(
        store,
        SITEMAP,
        downloaded.collected,
        &hosts,
        record,
        downloaded.sitemaps,
        downloaded.notes,
    )
}

/// Fetches the site's sitemap and stores its pages. The site is only held
/// open for writing once the download has finished, so reports keep working
/// while a large sitemap comes down.
pub fn fetch_sitemap(
    dir: &DataDir,
    slug: &str,
    opts: &OpenOptions,
    url: Option<&str>,
    get: &Get<'_>,
    progress: &mut Progress<'_>,
    cancel: &AtomicBool,
) -> Result<KnownReport> {
    let hosts = Store::open(dir, slug, Mode::ReadOnly, opts)?
        .settings()?
        .hosts;
    let downloaded = download(&hosts, url, get, progress, cancel)?;
    store_sitemap(&Store::open(dir, slug, Mode::ReadWrite, opts)?, downloaded)
}

/// Fetches the site's sitemap again when the stored one is more than a day
/// old, the age at which the bot IP ranges are refreshed too, from the
/// address it came from last time. For
/// callers that are about to ingest: `None` means there was nothing to do,
/// because no sitemap has been fetched for the site yet, the refresh is
/// switched off, or the stored one is recent enough.
pub fn refresh_if_stale(
    dir: &DataDir,
    slug: &str,
    opts: &OpenOptions,
    get: &Get<'_>,
    progress: &mut Progress<'_>,
    cancel: &AtomicBool,
) -> Result<Option<KnownReport>> {
    let now = Utc::now();
    let status = status(&Store::open(dir, slug, Mode::ReadOnly, opts)?)?;
    let Some(sitemap) = status.sitemap.filter(|_| status.refresh) else {
        return Ok(None);
    };
    let fresh = DateTime::parse_from_rfc3339(&sitemap.at).is_ok_and(|at| {
        now.signed_duration_since(at)
            .to_std()
            .is_ok_and(|age| age <= crate::bots::ranges::MAX_AGE)
    });
    if fresh {
        return Ok(None);
    }
    fetch_sitemap(
        dir,
        slug,
        opts,
        sitemap.source.as_deref(),
        get,
        progress,
        cancel,
    )
    .map(Some)
}

/// Splits delimited text into records, honouring double-quoted fields.
fn records(text: &str, separator: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
        } else if c == '"' && field.is_empty() {
            quoted = true;
        } else if c == separator {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' {
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else if c != '\r' {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Reads a list of URLs: a text file with one address or path per line, a
/// CSV file whose header names a URL column, or a sitemap saved to disk.
fn parse_list(bytes: &[u8], hosts: &[String]) -> std::result::Result<Collected, String> {
    let text = decode(bytes)?;
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let mut collected = Collected::default();
    if text.starts_with('<') {
        match parse_xml(text)? {
            Parsed::Urls(entries) => {
                for entry in &entries {
                    collected.add(&entry.loc, entry.lastmod.as_deref(), None, hosts, false);
                }
            }
            Parsed::Index(_) => {
                return Err(
                    "this is a sitemap index: it lists other sitemaps, not pages. Import the sitemaps it names, or fetch it by its address."
                        .to_owned(),
                );
            }
        }
        return Ok(collected);
    }

    let header = text.lines().next().unwrap_or("");
    let column = [',', ';', '\t'].into_iter().find_map(|separator| {
        let cells = records(header, separator).into_iter().next()?;
        let at = cells
            .iter()
            .position(|cell| URL_COLUMNS.contains(&cell.trim().to_ascii_lowercase().as_str()))?;
        Some((separator, at))
    });
    match column {
        Some((separator, at)) => {
            for row in records(text, separator).into_iter().skip(1) {
                if let Some(cell) = row.get(at).filter(|cell| !cell.trim().is_empty()) {
                    collected.add(cell, None, None, hosts, true);
                }
            }
        }
        None => {
            for line in text.lines().filter(|line| !line.trim().is_empty()) {
                collected.add(line, None, None, hosts, true);
            }
        }
    }
    if collected.known.len() > MAX_URLS {
        return Err(format!("more than {MAX_URLS} URLs"));
    }
    Ok(collected)
}

/// Imports a list of URLs from a file as the site's imported URLs, replacing
/// the last import. Sitemap URLs are kept alongside.
pub fn import(store: &Store, path: &Path) -> Result<KnownReport> {
    let file_error = |source| Error::File {
        path: path.to_owned(),
        source,
    };
    let size = std::fs::metadata(path).map_err(file_error)?.len();
    if size > MAX_TEXT_BYTES {
        return Err(Error::invalid(format!(
            "{} is too large to import as a list of URLs",
            path.display()
        )));
    }
    let bytes = std::fs::read(path).map_err(file_error)?;
    let hosts = store.settings()?.hosts;
    let collected = parse_list(&bytes, &hosts)
        .map_err(|message| Error::invalid(format!("{}: {message}", path.display())))?;
    let mut notes = Vec::new();
    if collected.known.is_empty() && collected.invalid > 0 {
        notes.push(format!(
            "The file should have one address or path per line, or be a CSV file whose first row names \
             a column {}.",
            URL_COLUMNS.join(", ")
        ));
    }
    let record = OriginStatus {
        urls: 0,
        at: String::new(),
        source: Some(path.to_string_lossy().into_owned()),
        found: None,
        sitemaps: Vec::new(),
    };
    replace(store, IMPORT, collected, &hosts, record, Vec::new(), notes)
}

/// Forgets every known URL, from the sitemap and from imports, and the
/// record of what changed between fetches. Returns how many URLs were removed.
pub fn clear(store: &Store) -> Result<u64> {
    let conn = &store.conn;
    conn.execute_batch(&format!("{HISTORY} BEGIN TRANSACTION"))?;
    let result = (|| -> Result<u64> {
        let removed = conn.execute("DELETE FROM known_urls", [])? as u64;
        conn.execute_batch("DELETE FROM known_fetches; DELETE FROM known_changes")?;
        conn.execute(
            "DELETE FROM meta WHERE key IN (?, ?)",
            params![meta_key(SITEMAP), meta_key(IMPORT)],
        )?;
        Ok(removed)
    })();
    conn.execute_batch(if result.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
    result
}

#[cfg(test)]
#[path = "known_tests.rs"]
mod tests;
