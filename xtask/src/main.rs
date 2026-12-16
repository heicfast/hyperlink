//! Repo automation. Subcommand `cleanroom` scans tracked source files for
//! vendor-derived strings (the reference app's UI copy) so none leak into
//! our codebase (project rule §2.5). The deny-list is generated as SHA-256
//! fingerprints only — see `denylist.rs`.

// A CLI tool: printing to stdout/stderr is its interface.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod denylist;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cleanroom") => {
            if let Err(count) = cleanroom() {
                eprintln!("cleanroom: FAILED — {count} vendor-derived string(s) found");
                std::process::exit(1);
            }
            println!("cleanroom: ok ({} fingerprints)", denylist::DENYLIST.len());
        }
        other => {
            eprintln!("usage: xtask <cleanroom>");
            let _ = other;
            std::process::exit(2);
        }
    }
}

fn cleanroom() -> Result<(), usize> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    collect_files(&root.join("crates"), &mut files);
    collect_files(&root.join("apps"), &mut files);
    collect_files(&root.join("xtask/src"), &mut files);

    let deny: HashSet<&str> = denylist::DENYLIST.iter().copied().collect();
    let mut hits = 0usize;
    for f in &files {
        if let Ok(text) = fs::read_to_string(f) {
            for line in text.lines() {
                let fp = fingerprint(line.trim());
                if deny.contains(fp.as_str()) {
                    eprintln!("vendor string in {}: {}", f.display(), fp);
                    hits += 1;
                }
            }
        }
    }
    if hits == 0 { Ok(()) } else { Err(hits) }
}

/// SHA-256 of the trimmed line, lowercase hex.
fn fingerprint(line: &str) -> String {
    let mut h = Sha256::new();
    h.update(line.as_bytes());
    let digest = h.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_files(&p, out);
        } else if matches!(
            p.extension().and_then(|s| s.to_str()),
            Some("rs" | "ts" | "tsx" | "json")
        ) {
            out.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denylist_hashes_are_well_formed() {
        assert!(!denylist::DENYLIST.is_empty(), "denylist must not be empty");
        for h in denylist::DENYLIST {
            assert_eq!(h.len(), 64, "not a sha-256 hex: {h}");
            assert!(
                h.bytes().all(|b| b.is_ascii_hexdigit()),
                "not lowercase hex: {h}"
            );
        }
    }

    #[test]
    fn fingerprint_is_stable_sha256() {
        // Deterministic check: sha256("test") starts with 9f86d081.
        assert!(fingerprint("test").starts_with("9f86d081884c7d65"));
    }
}
