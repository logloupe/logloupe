# Logloupe

A web server access log analyser: a Rust engine (`crates/core`) with a command-line tool (`crates/cli`) and a Tauri desktop app (`crates/app`). It verifies bots against published IP ranges and reverse DNS, finds bursts and what caused them, and produces block lists.

## Start here

- **[TODO.md](TODO.md)**: what is done, what is next, what is waiting on the owner, and what has not been verified. Read it before starting work. **Update it in the same commit as the work**: tick what you finished and add anything new.
- **[spec.md](spec.md)**: the design. Section numbers in TODO.md refer to it. Change the spec when a decision changes.
- **[README.md](README.md)**: how to build and use it, security notes, measured performance.
- **[docs/](docs/README.md)**: the user documentation, one page per screen or task, which the website renders. **Change the page in the same commit as the feature it describes.** `docs/README.md` has the rules and the front matter the website relies on.

## Rules that are easy to get wrong

- **All logic lives in `crates/core`.** A CLI command and an app command for the same feature call the same core function and return the same struct. The CLI and app only parse input and format output.
- **Build and test with `--release`**, always: `cargo test --workspace --release`. The bundled DuckDB takes 15 to 20 minutes to compile, and a debug build compiles a second copy. If `cargo` is not found, it is in `%USERPROFILE%\.cargo\bin`.
- **Before every commit**, run all three and commit only if each passes: `cargo fmt --all`, `cargo clippy --workspace --all-targets --release -- -D warnings`, `cargo test --workspace --release`. Do not chain the commit so that it runs after a failed check; one broken commit was pushed that way.
- **The app embeds `crates/app/dist` at compile time.** Run `pnpm build` in `crates/app` before building the app crate, or the build fails.
- **The app's `.exe` cannot be replaced while it is running.** Check for a running `logloupe-app` process before building, and ask the owner to close it.
- **Never put client data in the repository.** `samples/` holds real client logs and is git-ignored. Do not copy site names, URL paths, user agents, referrers or IP addresses from those logs into code, tests, fixtures, docs or screenshots. Use `example.com`, invented paths, and the documentation address ranges (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24, 2001:db8::/32). This has had to be cleaned up twice.
- **SSH fetch input is untrusted at both ends** (`crates/core/src/remote.rs`, spec 9.4). Hosts and path patterns go into an `ssh` command line and a remote shell script, so they pass `Remote::validate` first; file names the server returns pass `valid_name` before they are used. Do not widen the allowed characters or add a remote command without re-reading 9.4. Tests use a stand-in `Transport`; never point a test at a real server.
- **A sitemap is untrusted, and it names more addresses to fetch** (`crates/core/src/known.rs`, spec 6.4 "Known URLs"). A redirect, a robots.txt `Sitemap:` line or a child of an index is only requested when its host is one of the site's own; the HTTP library never follows redirects by itself. Do not loosen `same_site`, add an XML library that expands entities, or raise the limits without re-reading that section. Tests use a stand-in for the web; never make a real request from a test.
- **Log content is untrusted.** Values from logs go into the database through the appender, never into SQL text. Filter values are escaped with `report::quote`. Block-list entries are parsed and re-serialised, never passed through.
- **The app makes no network requests of its own.** The only outbound calls are ones the user starts (IP range lists, the geo database, reverse DNS, fetching logs over SSH, fetching a site's sitemap), and each can be switched off. Keep it that way; the content security policy enforces it for the frontend.
- **Edit files with the Edit tool**, not with scripts that rewrite source through shell heredocs. That is how escaped newlines were turned into literal ones.

## Working with the running app

- The installed app and the CLI share one data directory (override with `LOGLOUPE_DATA_DIR`). Use a scratch directory for experiments so the owner's sites are not touched.
- To drive the real app for testing or screenshots, start it with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` and run `node tools/screenshots.mjs 9333 <output-folder>`. That script shows how to navigate, set filters, select rows and capture.
- Screenshots must come from synthetic data: `cargo run --release -p logloupe-core --example gen_log -- --size 150MB --days 7 --out demo.log`.

## The website

logloupe.com is built in a separate session in `C:\laragon\www\logloupe`. It works from `PRODUCT-BRIEF.md` in that folder, and its docs section is rendered from this repository's `docs/` folder. When something the site describes changes (a feature, an output format it imitates, release status), update the brief and tell that session. If that session is not running, the brief is how it finds out. The repository is public; check TODO.md for whether a release has been published before telling the site it can offer a download.

## Releases

Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds the Windows installer and the command-line tool and attaches them to a **draft** GitHub release. The tag must match the version in `Cargo.toml` and `crates/app/src-tauri/tauri.conf.json`. A draft is published by hand, after the owner has installed it. Installers are unsigned for now.
