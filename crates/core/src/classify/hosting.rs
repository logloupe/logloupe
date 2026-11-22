//! Telling hosting networks (data centres, clouds, VPS and VPN providers)
//! from the access networks people browse from (spec 6.2.5).
//!
//! There is no free, offline list of which networks are which, so this is a
//! set of rules over the AS number and the owner's name that the network
//! database already gives. The rules are data, not code: see
//! `data/hosting.toml`.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result};

/// The rules shipped with the binary. `<data-dir>/hosting.toml` overrides them.
pub const DEFAULT_RULES: &str = include_str!("../../data/hosting.toml");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    hosting: Section,
    #[serde(default)]
    not_hosting: Section,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Section {
    asns: Vec<u32>,
    names: Vec<String>,
}

/// Lowercases and turns every run of other characters into one space, with a
/// space at each end, so that whole words can be found with `contains`.
fn words(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push(' ');
    for c in text.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// A name pattern as the text to look for in [`words`] output: whole words,
/// unless a `*` at either end leaves that side open.
fn needle(pattern: &str) -> Result<String> {
    let trimmed = pattern.trim();
    let open_start = trimmed.starts_with('*');
    let open_end = trimmed.ends_with('*');
    let core = words(trimmed);
    let core = core.trim();
    if core.is_empty() {
        return Err(Error::invalid(format!(
            "invalid hosting rules: the name '{pattern}' has no letters or digits"
        )));
    }
    Ok(format!(
        "{}{core}{}",
        if open_start { "" } else { " " },
        if open_end { "" } else { " " }
    ))
}

#[derive(Debug, Clone)]
pub struct HostingRules {
    hosting_asns: HashSet<u32>,
    hosting_names: Vec<String>,
    other_asns: HashSet<u32>,
    other_names: Vec<String>,
}

impl HostingRules {
    pub fn from_toml(text: &str) -> Result<Self> {
        let file: RulesFile = toml::from_str(text)
            .map_err(|e| Error::invalid(format!("invalid hosting rules: {e}")))?;
        let needles = |names: &[String]| names.iter().map(|n| needle(n)).collect::<Result<_>>();
        Ok(HostingRules {
            hosting_names: needles(&file.hosting.names)?,
            other_names: needles(&file.not_hosting.names)?,
            hosting_asns: file.hosting.asns.into_iter().collect(),
            other_asns: file.not_hosting.asns.into_iter().collect(),
        })
    }

    pub fn embedded() -> Self {
        Self::from_toml(DEFAULT_RULES).expect("bundled hosting.toml is valid")
    }

    /// Loads `<data-dir>/hosting.toml` when it exists, else the built-in rules.
    pub fn load(data_root: &Path) -> Result<Self> {
        match std::fs::read_to_string(data_root.join("hosting.toml")) {
            Ok(text) => Self::from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::embedded()),
            Err(e) => Err(e.into()),
        }
    }

    /// Whether a network is a hosting one. A numbered rule beats a name, and
    /// "not hosting" beats "hosting" at each step.
    pub fn is_hosting(&self, asn: u32, owner: Option<&str>) -> bool {
        if self.other_asns.contains(&asn) {
            return false;
        }
        if self.hosting_asns.contains(&asn) {
            return true;
        }
        let Some(owner) = owner else {
            return false;
        };
        let owner = words(owner);
        let any = |needles: &[String]| needles.iter().any(|n| owner.contains(n.as_str()));
        !any(&self.other_names) && any(&self.hosting_names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(text: &str) -> HostingRules {
        HostingRules::from_toml(text).unwrap()
    }

    #[test]
    fn names_match_whole_words_unless_starred() {
        let r = rules(
            r#"[hosting]
               names = ["ovh", "cloud*", "*host", "data center*", "liquid web"]"#,
        );
        assert!(r.is_hosting(1, Some("OVH SAS")));
        assert!(!r.is_hosting(1, Some("Movhaul Ltd")), "ovh is a whole word");
        assert!(r.is_hosting(1, Some("Example Clouds, Inc.")));
        assert!(r.is_hosting(1, Some("EXAMPLE-CLOUD")));
        assert!(
            !r.is_hosting(1, Some("Example Icloud")),
            "open at the end only"
        );
        assert!(r.is_hosting(1, Some("Bluehost")));
        assert!(!r.is_hosting(1, Some("Hostel Example")));
        assert!(r.is_hosting(1, Some("Example Data Centers B.V.")));
        assert!(r.is_hosting(1, Some("Liquid Web, L.L.C")));
        assert!(!r.is_hosting(1, Some("Liquid Example Web")));
        assert!(!r.is_hosting(1, Some("Example Broadband")));
        assert!(!r.is_hosting(1, None));
    }

    #[test]
    fn precedence_is_numbers_first_and_not_hosting_first() {
        let r = rules(
            r#"[hosting]
               asns = [64500, 64501]
               names = ["cloud*", "example"]
               [not_hosting]
               asns = [64501, 64502]
               names = ["cloudflare", "telecom*"]"#,
        );
        assert!(
            r.is_hosting(64500, Some("Example Telecom")),
            "number beats name"
        );
        assert!(
            !r.is_hosting(64501, Some("Example Cloud")),
            "not-hosting number wins"
        );
        assert!(!r.is_hosting(64502, Some("Example Cloud")));
        assert!(!r.is_hosting(64503, Some("Cloudflare, Inc.")));
        assert!(!r.is_hosting(64503, Some("Example Telecommunications")));
        assert!(r.is_hosting(64503, Some("Example Cloud")));
    }

    #[test]
    fn bundled_rules() {
        let r = HostingRules::embedded();
        for owner in [
            "Amazon.com, Inc.",
            "DigitalOcean, LLC",
            "Hetzner Online GmbH",
            "OVH SAS",
            "Akamai Connected Cloud",
            "Example Web Hosting Ltd",
            "Example Servers",
        ] {
            assert!(r.is_hosting(64500, Some(owner)), "{owner}");
        }
        for owner in [
            "Cloudflare, Inc.",
            "Akamai Technologies, Inc.",
            "Example Broadband Ltd",
            "Example Telecom Cloud",
            "Example Communications",
            "University of Example",
        ] {
            assert!(!r.is_hosting(64500, Some(owner)), "{owner}");
        }
        assert!(r.is_hosting(396_982, Some("Google LLC")));
        assert!(!r.is_hosting(64500, Some("Google LLC")));
        assert!(r.is_hosting(63949, Some("Akamai Technologies, Inc.")));
    }

    #[test]
    fn bad_files_are_refused() {
        assert!(HostingRules::from_toml("[hosting]\nnames = [\"*\"]").is_err());
        assert!(HostingRules::from_toml("[hosting]\nnmaes = []").is_err());
        assert!(HostingRules::from_toml("not toml").is_err());
    }
}
