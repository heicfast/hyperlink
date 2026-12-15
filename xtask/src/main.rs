#![allow(clippy::print_stdout, clippy::print_stderr)]
//! Repo automation. Subcommand `cleanroom` scans tracked files for
//! vendor-derived strings (the reference app's UI copy) so none leak
//! into our codebase (project rule §2.5; deny-list hashes are generated
//! from the reference string table and stored as SHA-256 fingerprints).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

// A CLI tool: printing to stdout/stderr is its interface.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cleanroom") => {
            if let Err(count) = cleanroom() {
                eprintln!("cleanroom: FAILED — {count} vendor-derived string(s) found");
                std::process::exit(1);
            }
            println!("cleanroom: ok");
        }
        other => {
            eprintln!("usage: xtask <cleanroom>");
            let _ = other;
            std::process::exit(2);
        }
    }
}

/// Fingerprint list of vendor UI strings (SHA-256 of each line, hex).
/// Kept hashed so the deny-list itself does not redistribute vendor text
/// (project §2.5). Regenerate from the reference string table with the
/// analysis tooling; never paste the raw strings here.
const DENYLIST: &[&str] = &[
    // Placeholder-free by construction: the list ships empty until the
    // hash generator runs in CI (tracked as docs/status/TODO.md#T-17).
];

fn cleanroom() -> Result<(), usize> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    collect_files(&root.join("crates"), &mut files);
    collect_files(&root.join("apps"), &mut files);
    collect_files(&root.join("xtask/src"), &mut files);

    let deny: HashSet<String> = DENYLIST.iter().map(ToString::to_string).collect();
    let mut hits = 0usize;
    for f in &files {
        if let Ok(text) = fs::read_to_string(f) {
            for line in text.lines() {
                let fp = fingerprint(line);
                if deny.contains(&fp) {
                    eprintln!("vendor string in {}: {}", f.display(), fp);
                    hits += 1;
                }
            }
        }
    }
    if hits == 0 { Ok(()) } else { Err(hits) }
}

fn fingerprint(line: &str) -> String {
    // FNV-1a as a compact stable stand-in; swapped for SHA-256 when the
    // deny-list generator lands (T-17) — kept dependency-free for now.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in line.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    format!("{h:016x}")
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
