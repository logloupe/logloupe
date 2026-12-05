//! SEO crawl reports (spec 6.4): what search engine crawlers fetched, how
//! often, and what the site answered.
//!
//! Every report here counts verified search engine crawlers unless the bot or
//! verified filter says otherwise. A URL is the path plus the query string,
//! shown as two columns.

use super::ColumnType::{Datetime, Float, Integer, String as Text};
use super::bots::{BOT_ROWS, SEEN, load_registry};
use super::{
    ColumnType, Filters, Granularity, ReportParams, ReportResult, Scope, TableSpec, UrlMatch, col,
    quote,
};
use crate::classify::source::SourceRules;
use crate::error::Result;
use crate::store::Store;

/// 304 is left out: it answers a conditional request and points nowhere.
const REDIRECT: &str = "r.status IN (301, 302, 303, 307, 308)";

const URLS: &str = "count(DISTINCT concat(r.path, '?', r.query)) AS urls";

const HOUSEKEEPING: &str = "(r.path = '/robots.txt'
     OR regexp_matches(lower(r.path), 'sitemap[^/]*\\.(xml|xml\\.gz|txt)$'))";

/// Whose requests a report counts when no bot filter is set.
#[derive(Clone, Copy)]
enum Subject {
    SearchBots,
    Googlebot,
}

/// Narrows a condition on `BOT_ROWS` to the crawlers a report is about, and
/// names them. The verified state is left to the caller.
fn subject_condition(base: &str, subject: Subject, filters: &Filters) -> (&'static str, String) {
    let (who, mut filter) = match (subject, &filters.bot) {
        (Subject::Googlebot, _) => ("Googlebot", format!("{base} AND u.bot_key = 'googlebot'")),
        (Subject::SearchBots, Some(_)) => ("the chosen bot", base.to_owned()),
        (Subject::SearchBots, None) => (
            "search engine crawlers",
            format!("{base} AND b.kind = 'search'"),
        ),
    };
    filter.push_str(" AND r.path IS NOT NULL");
    (who, filter)
}

/// The shared scope plus the condition that narrows `BOT_ROWS` to the
/// crawlers the report is about.
fn crawl_scope<'a>(
    store: &'a Store,
    params: &'a ReportParams,
    subject: Subject,
) -> Result<(Scope<'a>, String)> {
    let mut scope = Scope::new(store, params)?;
    scope.raw_only();
    load_registry(&scope, store)?;
    let filters = &params.filters;
    let (who, mut filter) = subject_condition(&scope.filter, subject, filters);

    match &filters.verified {
        Some(state) => scope.notes.push(format!(
            "This report counts requests from {who} whose verified state is {}.",
            state.to_ascii_lowercase()
        )),
        None => {
            let (unverifiable, fake) = scope.conn().query_row(
                &format!(
                    "SELECT count(*) FILTER (WHERE r.bot_verify = 'unverifiable'),
                            count(*) FILTER (WHERE r.bot_verify = 'fake')
                     FROM {BOT_ROWS} WHERE {filter}"
                ),
                [],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )?;
            filter.push_str(" AND r.bot_verify = 'verified'");
            scope.notes.push(match (subject, &filters.bot) {
                (Subject::SearchBots, None) => {
                    "This report counts requests from search engine crawlers (Googlebot, Bingbot and \
                     the like) whose address was verified. Filter by bot to look at one crawler, or at \
                     a bot of another kind."
                        .to_owned()
                }
                _ => format!(
                    "This report counts requests from {who} whose address was verified."
                ),
            });
            if unverifiable > 0 {
                scope.notes.push(format!(
                    "{unverifiable} request(s) from {who} could not be verified and are left out. That \
                     happens when the operator publishes no usable address list, or none is cached (run \
                     `logloupe ranges update`). Filter by the verified state `unverifiable` to see them."
                ));
            }
            if fake > 0 {
                scope.notes.push(format!(
                    "{fake} request(s) claiming to be {who} came from outside the published address \
                     ranges and are left out. The fake-bots report lists them."
                ));
            }
        }
    }
    Ok((scope, filter))
}

fn bucket(params: &ReportParams) -> (&'static str, ColumnType) {
    match params.granularity {
        Some(Granularity::Hour) => ("date_trunc('hour', r.ts_local)", Datetime),
        _ => ("CAST(r.ts_local AS DATE)", ColumnType::Date),
    }
}

/// True for static assets and internal endpoints, by the same rules ingest
/// uses to tell pages from everything else.
fn asset_condition() -> String {
    let rules = SourceRules::with_defaults(&[]);
    let mut clauses: Vec<String> = rules
        .non_page_prefixes()
        .iter()
        .map(|prefix| format!("starts_with(r.path, {})", quote(prefix)))
        .collect();
    let extensions: Vec<String> = rules
        .asset_extensions()
        .iter()
        .map(|ext| quote(ext))
        .collect();
    if !extensions.is_empty() {
        clauses.push(format!(
            "lower(regexp_extract(r.path, '\\.([^./]*)$', 1)) IN ({})",
            extensions.join(", ")
        ));
    }
    if clauses.is_empty() {
        "false".to_owned()
    } else {
        format!("({})", clauses.join(" OR "))
    }
}

pub fn crawl(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (scope, filter) = crawl_scope(store, params, Subject::SearchBots)?;
    let (bucket, bucket_type) = bucket(params);
    scope.finish(
        "crawl",
        vec![
            TableSpec {
                name: "by_bot",
                columns: vec![
                    col("bot", Text),
                    col("operator", Text),
                    col("hits", Integer),
                    col("urls", Integer),
                    col("bytes", Integer),
                    col("redirects", Integer),
                    col("errors", Integer),
                    col("first_seen", Datetime),
                    col("last_seen", Datetime),
                ],
                sql: format!(
                    "SELECT b.bot, b.operator, count(*) AS hits, {URLS},
                            coalesce(sum(r.bytes), 0) AS bytes,
                            count(*) FILTER (WHERE {REDIRECT}) AS redirects,
                            count(*) FILTER (WHERE r.status >= 400) AS errors, {SEEN}
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2"
                ),
                order_by: "hits DESC, bot",
                totals: Some((
                    vec![
                        col("hits", Integer),
                        col("urls", Integer),
                        col("bytes", Integer),
                    ],
                    format!(
                        "SELECT count(*) AS hits, {URLS}, coalesce(sum(r.bytes), 0) AS bytes
                         FROM {BOT_ROWS} WHERE {filter}"
                    ),
                )),
            },
            TableSpec {
                name: "series",
                columns: vec![
                    col("bucket", bucket_type),
                    col("bot", Text),
                    col("hits", Integer),
                ],
                sql: format!(
                    "SELECT {bucket} AS bucket, b.bot, count(*) AS hits
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2"
                ),
                order_by: "bucket, hits DESC, bot",
                totals: None,
            },
            TableSpec {
                name: "directories",
                columns: vec![
                    col("directory", Text),
                    col("hits", Integer),
                    col("share", Float),
                    col("urls", Integer),
                    col("bytes", Integer),
                    col("errors", Integer),
                    col("last_seen", Datetime),
                ],
                sql: format!(
                    "SELECT CASE WHEN r.path LIKE '/%/%' THEN '/' || split_part(r.path, '/', 2) || '/'
                                 ELSE '/' END AS directory,
                            count(*) AS hits,
                            round(100.0 * count(*) / sum(count(*)) OVER (), 1) AS share,
                            {URLS}, coalesce(sum(r.bytes), 0) AS bytes,
                            count(*) FILTER (WHERE r.status >= 400) AS errors,
                            strftime(max(r.ts_local), '%Y-%m-%d %H:%M:%S') AS last_seen
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1"
                ),
                order_by: "hits DESC, directory",
                totals: None,
            },
        ],
    )
}

pub fn crawled_urls(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (mut scope, filter) = crawl_scope(store, params, Subject::SearchBots)?;
    let timed: bool = scope.conn().query_row(
        &format!("SELECT count(*) > 0 FROM {BOT_ROWS} WHERE {filter} AND r.request_ms IS NOT NULL"),
        [],
        |row| row.get(0),
    )?;

    let mut url_columns = vec![
        col("path", Text),
        col("query", Text),
        col("hits", Integer),
        col("first_seen", Datetime),
        col("last_seen", Datetime),
        col("last_status", Integer),
        col("avg_bytes", Integer),
    ];
    if timed {
        url_columns.push(col("avg_ms", Integer));
    }
    let urls_sql = format!(
        "SELECT r.path, r.query, count(*) AS hits, {SEEN},
                arg_max(r.status, r.ts) AS last_status,
                round(avg(r.bytes) FILTER (WHERE r.status <> 304)) AS avg_bytes,
                round(avg(r.request_ms)) AS avg_ms
         FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2"
    );
    let mut specs = vec![
        TableSpec {
            name: "urls",
            columns: url_columns.clone(),
            sql: urls_sql.clone(),
            order_by: "hits DESC, path, query",
            totals: Some((
                vec![col("hits", Integer), col("urls", Integer)],
                format!("SELECT count(*) AS hits, {URLS} FROM {BOT_ROWS} WHERE {filter}"),
            )),
        },
        TableSpec {
            name: "least_crawled",
            columns: url_columns,
            sql: urls_sql,
            order_by: "hits, last_seen, path, query",
            totals: None,
        },
        TableSpec {
            name: "largest",
            columns: vec![
                col("path", Text),
                col("query", Text),
                col("hits", Integer),
                col("avg_bytes", Integer),
                col("max_bytes", Integer),
                col("total_bytes", Integer),
            ],
            sql: format!(
                "SELECT r.path, r.query, count(*) AS hits, round(avg(r.bytes)) AS avg_bytes,
                        max(r.bytes) AS max_bytes, sum(r.bytes) AS total_bytes
                 FROM {BOT_ROWS} WHERE {filter} AND r.status <> 304 AND r.bytes > 0 GROUP BY 1, 2"
            ),
            order_by: "avg_bytes DESC, path, query",
            totals: None,
        },
    ];
    scope.notes.push(
        "A URL is the path plus its query string. The least crawled table lists the same URLs from the \
         other end: fewest fetches first, then those fetched longest ago. Average bytes leaves out 304 \
         responses, which have no body."
            .to_owned(),
    );
    if timed {
        specs.push(TableSpec {
            name: "slowest",
            columns: vec![
                col("path", Text),
                col("query", Text),
                col("hits", Integer),
                col("avg_ms", Integer),
                col("max_ms", Integer),
            ],
            sql: format!(
                "SELECT r.path, r.query, count(*) AS hits, round(avg(r.request_ms)) AS avg_ms,
                        max(r.request_ms) AS max_ms
                 FROM {BOT_ROWS} WHERE {filter} AND r.request_ms IS NOT NULL GROUP BY 1, 2"
            ),
            order_by: "avg_ms DESC, path, query",
            totals: None,
        });
    } else {
        scope.notes.push(
            "These logs do not record how long each response took, so there are no response times and \
             no slowest URLs table."
                .to_owned(),
        );
    }
    scope.finish("crawled-urls", specs)
}

pub fn crawl_errors(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (mut scope, filter) = crawl_scope(store, params, Subject::SearchBots)?;
    let by_status = |name: &'static str, condition: &str| {
        TableSpec {
        name,
        columns: vec![
            col("path", Text),
            col("query", Text),
            col("status", Integer),
            col("hits", Integer),
            col("bots", Integer),
            col("first_seen", Datetime),
            col("last_seen", Datetime),
        ],
        sql: format!(
            "SELECT r.path, r.query, r.status, count(*) AS hits, count(DISTINCT b.bot) AS bots, {SEEN}
             FROM {BOT_ROWS} WHERE {filter} AND {condition} GROUP BY 1, 2, 3"
        ),
        order_by: "hits DESC, path, query, status",
        totals: Some((
            vec![col("hits", Integer), col("urls", Integer)],
            format!(
                "SELECT count(*) AS hits, {URLS} FROM {BOT_ROWS} WHERE {filter} AND {condition}"
            ),
        )),
    }
    };
    scope.notes.push(
        "Errors are responses with status 400 or above. Redirects are 301, 302, 303, 307 and 308; the \
         log does not record where a redirect points. A URL is inconsistent when it answered with more \
         than one status class in the period (a 304 counts as a success)."
            .to_owned(),
    );
    scope.finish(
        "crawl-errors",
        vec![
            by_status("errors", "r.status >= 400"),
            by_status("redirects", REDIRECT),
            TableSpec {
                name: "inconsistent",
                columns: vec![
                    col("path", Text),
                    col("query", Text),
                    col("statuses", Text),
                    col("hits", Integer),
                    col("last_status", Integer),
                    col("first_seen", Datetime),
                    col("last_seen", Datetime),
                ],
                sql: format!(
                    "SELECT r.path, r.query,
                            array_to_string(list_sort(list_distinct(list(CAST(r.status AS VARCHAR)))), ', ')
                              AS statuses,
                            count(*) AS hits, arg_max(r.status, r.ts) AS last_status, {SEEN}
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2
                     HAVING count(DISTINCT CASE WHEN r.status = 304 THEN 2
                                                ELSE CAST(floor(r.status / 100) AS INTEGER) END) > 1"
                ),
                order_by: "hits DESC, path, query",
                totals: None,
            },
        ],
    )
}

pub fn crawl_waste(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (mut scope, filter) = crawl_scope(store, params, Subject::SearchBots)?;
    let category = format!(
        "CASE WHEN r.status >= 400 THEN 'error'
              WHEN {REDIRECT} THEN 'redirect'
              WHEN {HOUSEKEEPING} THEN 'housekeeping'
              WHEN {} THEN 'asset'
              WHEN r.query IS NOT NULL THEN 'parameters'
              ELSE 'page' END",
        asset_condition()
    );
    // Digits and query values are replaced so that URLs differing only in
    // an ID, a page number or a value group together.
    let pattern = "regexp_replace(r.path, '[0-9]+', '#', 'g') || CASE WHEN r.query IS NULL THEN ''
         ELSE '?' || left(regexp_replace(r.query, '=[^&?]*', '=…', 'g'), 200) END";
    scope.notes.push(
        "Each request is counted once, in the first category it fits: error (status 400 or above), \
         redirect, housekeeping (robots.txt and sitemaps), asset, parameters (a URL with a query \
         string), then page. Errors, redirects and parameterised URLs are the usual crawl waste. Assets \
         are not waste in themselves: a search engine needs the style sheets and scripts to render a page."
            .to_owned(),
    );
    scope.notes.push(
        "A pattern is the URL with every run of digits replaced by # and every query value by …, so \
         URLs that differ only in an ID, a page number or a value group together."
            .to_owned(),
    );
    scope.finish(
        "crawl-waste",
        vec![
            TableSpec {
                name: "summary",
                columns: vec![
                    col("category", Text),
                    col("hits", Integer),
                    col("share", Float),
                    col("urls", Integer),
                    col("bytes", Integer),
                ],
                sql: format!(
                    "SELECT {category} AS category, count(*) AS hits,
                            round(100.0 * count(*) / sum(count(*)) OVER (), 1) AS share,
                            {URLS}, coalesce(sum(r.bytes), 0) AS bytes
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1"
                ),
                order_by: "hits DESC, category",
                totals: Some((
                    vec![col("hits", Integer), col("wasted", Integer)],
                    format!(
                        "SELECT count(*) AS hits,
                                count(*) FILTER (WHERE category IN ('error', 'redirect', 'parameters')) AS wasted
                         FROM (SELECT {category} AS category FROM {BOT_ROWS} WHERE {filter})"
                    ),
                )),
            },
            TableSpec {
                name: "patterns",
                columns: vec![
                    col("category", Text),
                    col("pattern", Text),
                    col("hits", Integer),
                    col("urls", Integer),
                    col("bytes", Integer),
                ],
                sql: format!(
                    "SELECT category, pattern, count(*) AS hits, count(DISTINCT url) AS urls,
                            coalesce(sum(bytes), 0) AS bytes
                     FROM (SELECT {category} AS category, {pattern} AS pattern,
                                  concat(r.path, '?', r.query) AS url, r.bytes
                           FROM {BOT_ROWS} WHERE {filter})
                     WHERE category IN ('error', 'redirect', 'parameters') GROUP BY 1, 2"
                ),
                order_by: "hits DESC, pattern, category",
                totals: None,
            },
        ],
    )
}

pub fn crawl_housekeeping(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (mut scope, filter) = crawl_scope(store, params, Subject::SearchBots)?;
    let filter = format!("{filter} AND {HOUSEKEEPING}");
    scope.notes.push(
        "Fetches of /robots.txt and of sitemap files (a file name containing `sitemap` and ending in \
         .xml, .xml.gz or .txt). Google's documentation says it treats a robots.txt that answers with a \
         server error (5xx) as blocking the whole site, and one that answers 404 as allowing everything."
            .to_owned(),
    );
    scope.finish(
        "crawl-housekeeping",
        vec![
            TableSpec {
                name: "by_bot",
                columns: vec![
                    col("bot", Text),
                    col("file", Text),
                    col("hits", Integer),
                    col("ok", Integer),
                    col("errors", Integer),
                    col("last_status", Integer),
                    col("first_seen", Datetime),
                    col("last_seen", Datetime),
                ],
                sql: format!(
                    "SELECT b.bot, CASE WHEN r.path = '/robots.txt' THEN 'robots.txt' ELSE 'sitemap' END AS file,
                            count(*) AS hits, count(*) FILTER (WHERE r.status IN (200, 304)) AS ok,
                            count(*) FILTER (WHERE r.status >= 400) AS errors,
                            arg_max(r.status, r.ts) AS last_status, {SEEN}
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2"
                ),
                order_by: "bot, file",
                totals: None,
            },
            TableSpec {
                name: "files",
                columns: vec![
                    col("path", Text),
                    col("bot", Text),
                    col("status", Integer),
                    col("hits", Integer),
                    col("last_seen", Datetime),
                ],
                sql: format!(
                    "SELECT r.path, b.bot, r.status, count(*) AS hits,
                            strftime(max(r.ts_local), '%Y-%m-%d %H:%M:%S') AS last_seen
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2, 3"
                ),
                order_by: "hits DESC, path, bot, status",
                totals: None,
            },
        ],
    )
}

/// A request's URL in the form known URLs are stored in: the path, plus the
/// query string when there is one.
const TARGET: &str = "(r.path || coalesce('?' || r.query, ''))";

const SUCCESS: &str = "(r.status BETWEEN 200 AND 299 OR r.status = 304)";

/// What two URLs share when they differ only by a trailing slash or by the
/// letter case of the path. The query string still has to match.
fn loose(path: &str, query: &str) -> String {
    format!("(lower(rtrim({path}, '/')) || coalesce('?' || {query}, ''))")
}

/// The first directory of a path column, as the crawl overview groups them.
fn directory(path: &str) -> String {
    format!(
        "CASE WHEN {path} LIKE '/%/%' THEN '/' || split_part({path}, '/', 2) || '/' ELSE '/' END"
    )
}

/// The site's known URLs, loaded for a report.
struct KnownSet {
    /// How many there are, before the path filter.
    urls: u64,
    exact: bool,
    /// SQL for a request's matching key, to compare with `loga_known.key`.
    request_key: String,
}

/// Makes the site's known URLs available to SQL as the temporary table
/// `loga_known` (one row per URL), narrowed by the path filter, and says in
/// the notes where they came from and how they are matched. `key` is what a
/// request has to equal to count as that URL; `loose` is always the loose
/// form, for pointing out near misses.
fn load_known(scope: &mut Scope<'_>, store: &Store, params: &ReportParams) -> Result<KnownSet> {
    let exact = params.url_match.unwrap_or_default() == UrlMatch::Exact;
    let narrowed = match &params.filters.path_prefix {
        Some(prefix) => format!("WHERE starts_with(path, {})", quote(prefix)),
        None => String::new(),
    };
    // Sites made before these were recorded per URL lack the columns until
    // their next fetch or import adds them.
    let has = |column: &str| -> Result<bool> {
        Ok(scope.conn().query_row(
            &format!(
                "SELECT count(*) > 0 FROM pragma_table_info('known_urls') WHERE name = '{column}'"
            ),
            [],
            |row| row.get(0),
        )?)
    };
    let sitemap = if has("sitemap")? {
        "max(sitemap)"
    } else {
        "NULL"
    };
    // Only a sitemap is fetched again and again, so only there does the
    // first sighting say when a URL was added.
    let listed_since = if has("first_seen")? {
        "CAST(min(first_seen) FILTER (WHERE origin = 'sitemap') AS DATE)"
    } else {
        "CAST(NULL AS DATE)"
    };
    scope.conn().execute_batch(&format!(
        "CREATE OR REPLACE TEMP TABLE loga_known AS
         SELECT url, path, query, source, lastmod, listed_since, {loose} AS loose,
                {key} AS key
         FROM (SELECT path AS url,
                      regexp_extract(path, '^[^?]*') AS path,
                      CASE WHEN contains(path, '?') THEN regexp_extract(path, '[?](.*)$', 1) END AS query,
                      coalesce({sitemap}, CASE WHEN count(DISTINCT origin) > 1 THEN 'sitemap, import'
                                               ELSE min(origin) END) AS source,
                      CAST(max(lastmod) AS DATE) AS lastmod,
                      {listed_since} AS listed_since
               FROM known_urls {narrowed} GROUP BY 1)",
        loose = loose("path", "query"),
        key = if exact {
            "url".to_owned()
        } else {
            loose("path", "query")
        },
    ))?;
    let request_key = if exact {
        TARGET.to_owned()
    } else {
        loose("r.path", "r.query")
    };
    let status = crate::known::status(store)?;
    if status.urls == 0 {
        scope.notes.push(
            "This site has no known URLs yet, so there is nothing to compare the crawl with. Fetch the \
             site's sitemap or import a list of URLs: `logloupe urls <site> sitemap` on the command \
             line, or Known URLs in the site's settings in the app (Sites, then the pencil)."
                .to_owned(),
        );
        return Ok(KnownSet {
            urls: 0,
            exact,
            request_key,
        });
    }
    let day = |at: &str| at.get(..10).unwrap_or(at).to_owned();
    let mut sources = Vec::new();
    if let Some(sitemap) = &status.sitemap {
        sources.push(format!(
            "{} from the sitemap, fetched on {}",
            sitemap.urls,
            day(&sitemap.at)
        ));
    }
    if let Some(import) = &status.import {
        sources.push(format!(
            "{} from a list imported on {}",
            import.urls,
            day(&import.at)
        ));
    }
    scope.notes.push(format!(
        "Known URLs: {} ({}). {}",
        status.urls,
        sources.join("; "),
        if exact {
            "URLs are matched exactly as written: a different trailing slash, letter case or query \
             string is a different URL. Loose matching (`--match loose`, or the switch in the app) \
             ignores a trailing slash and the letter case of the path."
        } else {
            "Loose matching is on: a trailing slash and the letter case of the path are ignored. The \
             query string still has to match."
        }
    ));
    Ok(KnownSet {
        urls: status.urls,
        exact,
        request_key,
    })
}

/// Known URLs that the crawlers did not fetch in the period (spec 6.4, item
/// 6), and known URLs that answered them with something other than a page.
pub fn uncrawled(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (mut scope, filter) = crawl_scope(store, params, Subject::SearchBots)?;
    let known = load_known(&mut scope, store, params)?;
    let key = &known.request_key;

    // When each known URL was last fetched, looking through every stored
    // log rather than only the period, to tell "not lately" from "never".
    let everything = ReportParams {
        from: None,
        to: None,
        ..params.clone()
    };
    let (_, mut ever) = subject_condition(
        &Scope::new(store, &everything)?.filter,
        Subject::SearchBots,
        &params.filters,
    );
    if params.filters.verified.is_none() {
        ever.push_str(" AND r.bot_verify = 'verified'");
    }
    scope.conn().execute_batch(&format!(
        "-- Every URL fetched in the period, exactly as it was asked for.
         CREATE OR REPLACE TEMP TABLE loga_fetched AS
         SELECT {TARGET} AS url, {loose} AS loose, {key} AS key, count(*) AS hits,
                arg_max(r.status, r.ts) AS last_status,
                strftime(max(r.ts_local), '%Y-%m-%d %H:%M:%S') AS last_seen
         FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2, 3;
         CREATE OR REPLACE TEMP TABLE loga_crawled AS SELECT DISTINCT key FROM loga_fetched;
         -- The busiest fetched address that differs from a known URL only loosely.
         CREATE OR REPLACE TEMP TABLE loga_near AS
         SELECT loose, arg_max(url, hits) AS fetched_as, arg_max(last_status, hits) AS fetched_status
         FROM loga_fetched GROUP BY 1;
         CREATE OR REPLACE TEMP TABLE loga_crawled_ever AS
         SELECT {key} AS key, strftime(max(r.ts_local), '%Y-%m-%d %H:%M:%S') AS last_crawled
         FROM {BOT_ROWS}
         WHERE {ever} AND {key} IN (SELECT key FROM loga_known) GROUP BY 1",
        loose = loose("r.path", "r.query"),
    ))?;

    let uncrawled = "loga_known k LEFT JOIN loga_crawled_ever e USING (key)
                     LEFT JOIN loga_near n USING (loose)
                     WHERE k.key NOT IN (SELECT key FROM loga_crawled)";
    let not_a_page = "loga_known k JOIN loga_fetched f USING (url)
                      WHERE NOT (f.last_status BETWEEN 200 AND 299 OR f.last_status = 304)";
    let mut url_columns = vec![
        col("path", Text),
        col("query", Text),
        col("source", Text),
        col("lastmod", ColumnType::Date),
        col("listed_since", ColumnType::Date),
        col("last_crawled", Datetime),
    ];
    if known.urls > 0 {
        scope.notes.push(
            "A URL is listed as uncrawled when none of the crawlers this report counts fetched it in \
             the period. Last crawled looks through every stored log, not only the period; when it is \
             empty, no stored log shows a fetch at all. Source is the sitemap file that lists the URL, \
             and listed since is the day a fetch of the sitemap first found it there."
                .to_owned(),
        );
        let (near, problems): (i64, i64) = scope.conn().query_row(
            &format!(
                "SELECT (SELECT count(*) FROM {uncrawled} AND n.fetched_as IS NOT NULL),
                        (SELECT count(*) FROM {not_a_page})"
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        if known.exact && near > 0 {
            scope.notes.push(format!(
                "{near} uncrawled URL(s) were fetched at an address that differs only by a trailing \
                 slash or letter case: see the fetched as column, with the status that address last \
                 answered. Either the list has the wrong form of the URL, or the site answers at both. \
                 Loose matching counts these as crawled."
            ));
        }
        if problems > 0 {
            scope.notes.push(format!(
                "{problems} known URL(s) last answered the crawlers with a redirect or an error: the \
                 problems table. A sitemap should list only addresses that answer with the page itself, \
                 so each is either a wrong entry in the sitemap or a fault on the site."
            ));
        }
    }
    if known.exact {
        url_columns.push(col("fetched_as", Text));
        url_columns.push(col("fetched_status", Integer));
    }
    let counts = |group: &str| {
        format!(
            "SELECT {group} count(*) AS known, count(c.key) AS crawled,
                    count(*) - count(c.key) AS uncrawled,
                    round(100.0 * (count(*) - count(c.key)) / nullif(count(*), 0), 1) AS share
             FROM loga_known k LEFT JOIN loga_crawled c USING (key)"
        )
    };
    let breakdown = |name: &'static str, label: &'static str, group: String| TableSpec {
        name,
        columns: vec![
            col(label, Text),
            col("known", Integer),
            col("crawled", Integer),
            col("uncrawled", Integer),
            col("share", Float),
        ],
        sql: format!("{} GROUP BY 1", counts(&format!("{group} AS {label},"))),
        order_by: if label == "sitemap" {
            "uncrawled DESC, sitemap"
        } else {
            "uncrawled DESC, directory"
        },
        totals: None,
    };
    scope.finish(
        "uncrawled",
        vec![
            TableSpec {
                name: "urls",
                columns: url_columns,
                sql: format!(
                    "SELECT k.path, k.query, k.source, k.lastmod, k.listed_since, e.last_crawled,
                            n.fetched_as, n.fetched_status
                     FROM {uncrawled}"
                ),
                order_by: "last_crawled NULLS FIRST, path, query",
                totals: Some((
                    vec![
                        col("known", Integer),
                        col("crawled", Integer),
                        col("uncrawled", Integer),
                    ],
                    counts(""),
                )),
            },
            TableSpec {
                name: "problems",
                columns: vec![
                    col("path", Text),
                    col("query", Text),
                    col("status", Integer),
                    col("hits", Integer),
                    col("last_seen", Datetime),
                    col("source", Text),
                ],
                sql: format!(
                    "SELECT k.path, k.query, f.last_status AS status, f.hits, f.last_seen, k.source
                     FROM {not_a_page}"
                ),
                order_by: "hits DESC, path, query",
                totals: Some((
                    vec![col("urls", Integer)],
                    format!("SELECT count(*) AS urls FROM {not_a_page}"),
                )),
            },
            breakdown("by_sitemap", "sitemap", "k.source".to_owned()),
            breakdown("directories", "directory", directory("k.path")),
        ],
    )
}

/// URLs the crawlers fetched that are not among the known URLs (spec 6.4,
/// item 7): pages only, leaving out what the crawl-waste report already
/// covers.
pub fn orphan_urls(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (mut scope, filter) = crawl_scope(store, params, Subject::SearchBots)?;
    let known = load_known(&mut scope, store, params)?;
    let unknown = format!(
        "{filter} AND {} AND NOT EXISTS (SELECT 1 FROM loga_known k WHERE k.key = {})",
        if known.urls > 0 { "true" } else { "false" },
        known.request_key
    );
    let pages = format!(
        "{unknown} AND r.query IS NULL AND NOT {HOUSEKEEPING} AND NOT {}",
        asset_condition()
    );
    scope.conn().execute_batch(&format!(
        "CREATE OR REPLACE TEMP TABLE loga_orphans AS
         SELECT o.*, n.known_as
         FROM (SELECT r.path, count(*) AS hits, count(DISTINCT b.bot) AS bots, {SEEN},
                      arg_max(r.status, r.ts) AS last_status
               FROM {BOT_ROWS} WHERE {pages} GROUP BY 1
               HAVING arg_max({SUCCESS}, r.ts)) o
         LEFT JOIN (SELECT loose, min(url) AS known_as FROM loga_known GROUP BY 1) n
                ON n.loose = lower(rtrim(o.path, '/'))"
    ))?;
    let mut url_columns = vec![
        col("path", Text),
        col("hits", Integer),
        col("bots", Integer),
        col("first_seen", Datetime),
        col("last_seen", Datetime),
        col("last_status", Integer),
    ];
    if known.exact {
        url_columns.push(col("known_as", Text));
    }
    if known.urls > 0 {
        let (parameterised, near): (i64, i64) = scope.conn().query_row(
            &format!(
                "SELECT (SELECT count(DISTINCT {TARGET}) FROM {BOT_ROWS}
                         WHERE {unknown} AND r.query IS NOT NULL AND {SUCCESS}),
                        (SELECT count(*) FROM loga_orphans WHERE known_as IS NOT NULL)"
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        scope.notes.push(
            "An orphan is a page the crawlers fetched that is not among the known URLs, and that \
             answered successfully the last time it was fetched. Assets, robots.txt and sitemaps, and \
             URLs whose last answer was an error or a redirect are left out."
                .to_owned(),
        );
        if known.exact && near > 0 {
            scope.notes.push(format!(
                "{near} orphan(s) differ from a known URL only by a trailing slash or letter case: \
                 see the known as column. The site answers at an address the list does not use, where \
                 it would normally redirect to the listed one. Loose matching leaves these out."
            ));
        }
        if parameterised > 0 {
            scope.notes.push(format!(
                "{parameterised} crawled URL(s) with a query string are not among the known URLs \
                 either. They are left out here; the crawl-waste report groups them by pattern."
            ));
        }
    }
    scope.finish(
        "orphan-urls",
        vec![
            TableSpec {
                name: "urls",
                columns: url_columns,
                sql: "SELECT * FROM loga_orphans".to_owned(),
                order_by: "hits DESC, path",
                totals: Some((
                    vec![col("urls", Integer), col("hits", Integer)],
                    "SELECT count(*) AS urls, coalesce(sum(hits), 0) AS hits FROM loga_orphans"
                        .to_owned(),
                )),
            },
            TableSpec {
                name: "directories",
                columns: vec![
                    col("directory", Text),
                    col("urls", Integer),
                    col("hits", Integer),
                    col("last_seen", Datetime),
                ],
                sql: format!(
                    "SELECT {} AS directory, count(*) AS urls, sum(hits) AS hits,
                            max(last_seen) AS last_seen
                     FROM loga_orphans GROUP BY 1",
                    directory("path")
                ),
                order_by: "urls DESC, directory",
                totals: None,
            },
        ],
    )
}

/// What each fetch of the sitemap found added or removed since the one
/// before (spec 6.4, "Sitemap history").
pub fn sitemap_changes(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let mut scope = Scope::new(store, params)?;
    load_registry(&scope, store)?;
    let conn = scope.conn();
    // Sites that have not fetched a sitemap since this was added have no record yet.
    let recorded: bool = conn.query_row(
        "SELECT count(*) = 2 FROM information_schema.tables
         WHERE table_schema = 'main' AND table_name IN ('known_fetches', 'known_changes')",
        [],
        |row| row.get(0),
    )?;
    let narrowed = match &params.filters.path_prefix {
        Some(prefix) => format!("AND starts_with(path, {})", quote(prefix)),
        None => String::new(),
    };
    conn.execute_batch(&if recorded {
        format!(
            "CREATE OR REPLACE TEMP TABLE loga_fetches AS
             SELECT strftime(seen_at, '%Y-%m-%d %H:%M:%S') AS fetched, urls, added, removed
             FROM known_fetches WHERE origin = 'sitemap';
             CREATE OR REPLACE TEMP TABLE loga_changes AS
             SELECT strftime(seen_at, '%Y-%m-%d %H:%M:%S') AS noticed, change, path AS url,
                    regexp_extract(path, '^[^?]*') AS path,
                    CASE WHEN contains(path, '?') THEN regexp_extract(path, '[?](.*)$', 1) END AS query,
                    sitemap, CAST(lastmod AS DATE) AS lastmod
             FROM known_changes WHERE origin = 'sitemap' {narrowed}"
        )
    } else {
        "CREATE OR REPLACE TEMP TABLE loga_fetches AS
         SELECT NULL::VARCHAR AS fetched, 0 AS urls, 0 AS added, 0 AS removed WHERE false;
         CREATE OR REPLACE TEMP TABLE loga_changes AS
         SELECT NULL::VARCHAR AS noticed, NULL::VARCHAR AS change, NULL::VARCHAR AS url,
                NULL::VARCHAR AS path, NULL::VARCHAR AS query, NULL::VARCHAR AS sitemap,
                NULL::DATE AS lastmod WHERE false"
            .to_owned()
    })?;

    // The last fetch of each changed URL in any stored log, whatever the
    // date range: a removed page still being crawled is worth seeing.
    let everything = ReportParams {
        from: None,
        to: None,
        filters: Filters {
            path_prefix: None,
            ..params.filters.clone()
        },
        ..params.clone()
    };
    let (_, mut ever) = subject_condition(
        &Scope::new(store, &everything)?.filter,
        Subject::SearchBots,
        &params.filters,
    );
    if params.filters.verified.is_none() {
        ever.push_str(" AND r.bot_verify = 'verified'");
    }
    conn.execute_batch(&format!(
        "CREATE OR REPLACE TEMP TABLE loga_crawled_ever AS
         SELECT {TARGET} AS url, strftime(max(r.ts_local), '%Y-%m-%d %H:%M:%S') AS last_crawled
         FROM {BOT_ROWS}
         WHERE {ever} AND {TARGET} IN (SELECT url FROM loga_changes) GROUP BY 1"
    ))?;
    let fetches: i64 = conn.query_row("SELECT count(*) FROM loga_fetches", [], |row| row.get(0))?;
    scope.notes.push(match fetches {
        0 => "No sitemap fetch has been recorded for this site yet. Fetch its sitemap (Known URLs in \
              the site's settings, or `logloupe urls <site> sitemap`); from the second fetch on, this \
              report shows which URLs were added and removed."
            .to_owned(),
        1 => "The sitemap has been fetched once, which is where the record starts. Changes show from \
              the next fetch on."
            .to_owned(),
        _ => "Each row is a URL that one fetch of the sitemap found added or removed since the fetch \
              before. Noticed is when that fetch ran (UTC), not when the site changed: a change is only \
              seen at the next fetch. Last crawled is the last fetch by a verified search crawler in \
              any stored log, in the site's time zone. The date range does not narrow this report."
            .to_owned(),
    });
    scope.finish(
        "sitemap-changes",
        vec![
            TableSpec {
                name: "changes",
                columns: vec![
                    col("noticed", Datetime),
                    col("change", Text),
                    col("path", Text),
                    col("query", Text),
                    col("sitemap", Text),
                    col("lastmod", ColumnType::Date),
                    col("last_crawled", Datetime),
                ],
                sql: "SELECT c.noticed, c.change, c.path, c.query, c.sitemap, c.lastmod, e.last_crawled
                      FROM loga_changes c LEFT JOIN loga_crawled_ever e USING (url)"
                    .to_owned(),
                order_by: "noticed DESC, change, path, query",
                totals: Some((
                    vec![col("added", Integer), col("removed", Integer)],
                    "SELECT count(*) FILTER (WHERE change = 'added') AS added,
                            count(*) FILTER (WHERE change = 'removed') AS removed
                     FROM loga_changes"
                        .to_owned(),
                )),
            },
            TableSpec {
                name: "fetches",
                columns: vec![
                    col("fetched", Datetime),
                    col("urls", Integer),
                    col("added", Integer),
                    col("removed", Integer),
                ],
                sql: "SELECT * FROM loga_fetches".to_owned(),
                order_by: "fetched DESC",
                totals: None,
            },
        ],
    )
}

pub fn googlebot(store: &Store, params: &ReportParams) -> Result<ReportResult> {
    let (mut scope, filter) = crawl_scope(store, params, Subject::Googlebot)?;
    let (bucket, bucket_type) = bucket(params);
    let crawler = "CASE WHEN contains(lower(u.ua), 'googlebot-image') THEN 'Googlebot Image'
              WHEN contains(lower(u.ua), 'googlebot-video') THEN 'Googlebot Video'
              WHEN contains(lower(u.ua), 'googlebot-news') THEN 'Googlebot News'
              WHEN contains(lower(u.ua), 'android') OR contains(lower(u.ua), 'mobile')
                THEN 'Googlebot Smartphone'
              ELSE 'Googlebot Desktop' END";
    scope.notes.push(
        "Which Googlebot fetched the site, told apart by user agent: the smartphone crawler names a \
         phone, the desktop crawler does not. Google indexes from the smartphone crawler, so it should \
         be doing most of the crawling."
            .to_owned(),
    );
    scope.finish(
        "googlebot",
        vec![
            TableSpec {
                name: "by_crawler",
                columns: vec![
                    col("crawler", Text),
                    col("hits", Integer),
                    col("share", Float),
                    col("urls", Integer),
                    col("bytes", Integer),
                    col("errors", Integer),
                ],
                sql: format!(
                    "SELECT {crawler} AS crawler, count(*) AS hits,
                            round(100.0 * count(*) / sum(count(*)) OVER (), 1) AS share,
                            {URLS}, coalesce(sum(r.bytes), 0) AS bytes,
                            count(*) FILTER (WHERE r.status >= 400) AS errors
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1"
                ),
                order_by: "hits DESC, crawler",
                totals: Some((
                    vec![col("hits", Integer)],
                    format!("SELECT count(*) AS hits FROM {BOT_ROWS} WHERE {filter}"),
                )),
            },
            TableSpec {
                name: "series",
                columns: vec![
                    col("bucket", bucket_type),
                    col("crawler", Text),
                    col("hits", Integer),
                ],
                sql: format!(
                    "SELECT {bucket} AS bucket, {crawler} AS crawler, count(*) AS hits
                     FROM {BOT_ROWS} WHERE {filter} GROUP BY 1, 2"
                ),
                order_by: "bucket, hits DESC, crawler",
                totals: None,
            },
        ],
    )
}
