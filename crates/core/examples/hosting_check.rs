//! Shows what the hosting rules (`data/hosting.toml`, or the copy in the data
//! directory) make of every network in the installed ASN database: the
//! largest networks counted as hosting, and the largest that are not. Run it
//! after editing the rules to see what a change catches.
//!
//! `cargo run --release -p logloupe-core --example hosting_check -- [--data-dir DIR] [--top N] [--find TEXT]`
//!
//! `--find` lists every network whose owner's name contains the text, with
//! the verdict for each.

use std::path::PathBuf;

use logloupe_core::classify::HostingRules;
use logloupe_core::geo::GeoDb;
use logloupe_core::store::DataDir;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut data_dir = None;
    let mut top = 60usize;
    let mut find = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--data-dir" => data_dir = Some(PathBuf::from(value()?)),
            "--top" => top = value()?.parse()?,
            "--find" => find = Some(value()?.to_lowercase()),
            other => return Err(format!("unknown argument {other}").into()),
        }
    }

    let data = DataDir::resolve(data_dir)?;
    let rules = HostingRules::load(data.root())?;
    let owners = GeoDb::load(data.root()).asn_owners();
    if owners.is_empty() {
        return Err("no network (ASN) database installed; run `logloupe geo update`".into());
    }

    if let Some(text) = find {
        for (asn, name, blocks) in &owners {
            if name.to_lowercase().contains(&text) {
                let verdict = if rules.is_hosting(*asn, Some(name)) {
                    "hosting"
                } else {
                    "-"
                };
                println!("{verdict:8} AS{asn:<7} {blocks:>7}  {name}");
            }
        }
        return Ok(());
    }

    let (hosting, other): (Vec<_>, Vec<_>) = owners
        .iter()
        .partition(|(asn, name, _)| rules.is_hosting(*asn, Some(name)));
    println!(
        "{} networks, {} counted as hosting.",
        owners.len(),
        hosting.len()
    );
    for (title, list) in [("Hosting", hosting), ("Not hosting", other)] {
        println!("\n{title}, largest first (AS number, address blocks, owner):");
        for (asn, name, blocks) in list.into_iter().take(top) {
            println!("  AS{asn:<7} {blocks:>7}  {name}");
        }
    }
    Ok(())
}
