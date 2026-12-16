//! Repo automation. Subcommand `cleanroom` scans tracked source files for
//! vendor-derived strings (the reference app's UI copy) so none leak into
//! our codebase (project rule §2.5). The deny-list is generated as SHA-256
//! fingerprints only — see `denylist.rs`.
//!
//! Subcommand `wiring` cross-checks the desktop UI against the Tauri
//! backend: every `invoke("cmd")` the frontend can issue must name a
//! registered `#[tauri::command]`, every defined command must be
//! registered, and interactive elements must be wired (the "every
//! button works" gate).

// A CLI tool: printing to stdout/stderr is its interface.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod denylist;

use std::collections::{BTreeSet, HashSet};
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
        Some("wiring") => {
            if let Err(count) = wiring() {
                eprintln!("wiring: FAILED — {count} problem(s) found");
                std::process::exit(1);
            }
            println!("wiring: ok");
        }
        other => {
            eprintln!("usage: xtask <cleanroom|wiring>");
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

/// UI↔backend wiring gate: every `invoke`d command must be a
/// registered `#[tauri::command]`, every defined command must be
/// registered, and interactive JSX elements must carry handlers.
fn wiring() -> Result<(), usize> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let problems = &mut Vec::new();
    let lib = match fs::read_to_string(root.join("apps/desktop/src-tauri/src/lib.rs")) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("wiring: cannot read lib.rs: {e}");
            return Err(1);
        }
    };

    // 1. Registered commands: union of every generate_handler! list
    //    (the shipping build and any cfg variant).
    let registered: BTreeSet<&str> = lib
        .match_indices("generate_handler![")
        .filter_map(|(i, _)| lib[i + "generate_handler![".len()..].split(']').next())
        .flat_map(|list| list.split_whitespace())
        .map(|tok| tok.trim_end_matches(','))
        .collect();
    if registered.is_empty() {
        problems.push("no generate_handler! list found in lib.rs".to_string());
    }

    // 2. Defined commands: the fn after each #[tauri::command].
    let defined: Vec<&str> = lib
        .lines()
        .collect::<Vec<_>>()
        .windows(6)
        .filter(|w| w.iter().any(|l| l.trim() == "#[tauri::command]"))
        .filter_map(|w| {
            w.iter()
                .find_map(|l| {
                    l.trim_start()
                        .strip_prefix("async fn ")
                        .or_else(|| l.trim_start().strip_prefix("fn "))
                })
                .and_then(|rest| rest.split('(').next())
        })
        .collect();
    for name in &defined {
        if !registered.contains(name) {
            problems.push(format!("command `{name}` is defined but not registered"));
        }
    }

    // 3. Frontend invokes + interactive elements across ui/src.
    let ui_dir = root.join("apps/desktop/ui/src");
    let mut files = Vec::new();
    collect_files(&ui_dir, &mut files);
    for f in &files {
        let text = fs::read_to_string(f).unwrap_or_default();
        let name = f.file_name().and_then(|s| s.to_str()).unwrap_or("?");
        for (idx, call) in invoked_commands(&text) {
            if !registered.contains(call.as_str()) {
                problems.push(format!(
                    "{name}: byte {idx}: invoke(\"{call}\") has no registered handler"
                ));
            }
        }
        for (idx, issue) in unwired_elements(&text) {
            problems.push(format!("{name}:{idx} {issue}"));
        }
    }
    for p in problems.iter() {
        eprintln!("wiring: {p}");
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.len())
    }
}

/// Extract `invoke("name")` / `invoke<T>("name")` call sites as
/// `(byte index, command name)` pairs (pure scan; the bridge is the
/// only caller of tauri's invoke). Whitespace may appear only between
/// `invoke` / generics / `(` / the quoted name — anything else (e.g.
/// the word "invoke" in prose) is skipped, so names are never
/// misattributed to unrelated code.
fn invoked_commands(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut base = 0usize;
    while let Some(rel) = rest.find("invoke") {
        let at = base + rel;
        let after = &rest[rel + "invoke".len()..];
        // Skip optional generics `<...>` (balanced angle count).
        let mut tail = after;
        let trimmed = after.trim_start();
        if trimmed.starts_with('<') {
            let mut depth = 0i32;
            for (i, c) in trimmed.char_indices() {
                match c {
                    '<' => depth += 1,
                    '>' => {
                        depth -= 1;
                        if depth == 0 {
                            tail = &trimmed[i + 1..];
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        // The call must open right here (whitespace only), and the
        // first argument must be a plain string literal.
        if let Some(name) = parse_invoke_call(tail) {
            out.push((at, name));
        }
        let skip = rel + "invoke".len();
        rest = &rest[skip..];
        base += skip;
    }
    out
}

/// `tail` starts right after `invoke` (plus optional generics):
/// `( "name"` with whitespace only between the tokens.
fn parse_invoke_call(tail: &str) -> Option<String> {
    let paren = tail.find('(')?;
    if !tail[..paren].trim().is_empty() {
        return None;
    }
    let args = &tail[paren + 1..];
    let q1 = args.find('"')?;
    if !args[..q1].trim().is_empty() {
        return None;
    }
    let len = args[q1 + 1..].find('"')?;
    Some(args[q1 + 1..q1 + 1 + len].to_string())
}

/// Report `<button>` without `onClick`, `<select>`/`<input>` without
/// `onChange` unless disabled/readOnly (1-based line numbers).
/// Opening tags may span lines: each check scans from `<tag` to the
/// first `>` in the raw text.
fn unwired_elements(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (tag, want, issue) in [
        ("button", "onClick=", "button has no onClick handler"),
        ("select", "onChange=", "select has no onChange handler"),
        ("input", "onChange=", "input has no onChange handler"),
    ] {
        let opener = format!("<{tag}");
        let mut rest = text;
        let mut base = 0usize;
        while let Some(rel) = rest.find(&opener) {
            let at = base + rel;
            let end_rel = text[at..].find('>').map_or(text.len() - at, |i| i + 1);
            let open = &text[at..at + end_rel];
            let exempt = open.contains("disabled") || open.contains("readOnly");
            if !open.contains(want) && !exempt {
                let line = text[..at].matches('\n').count() + 1;
                out.push((line, issue.to_string()));
            }
            let skip = rel + opener.len();
            rest = &rest[skip..];
            base += skip;
        }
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

    #[test]
    fn invoke_call_sites_are_extracted() {
        let src = r#"
            // prose: invoke rejects, see below
            const a = await invoke<string>("ping_device");
            const b = await invoke<FrameLogDto[]>("frame_log");
            const c = await invoke ("app_version");
            const d = await invoke<string>("connect_device", { id });
        "#;
        assert_eq!(
            invoked_commands(src)
                .into_iter()
                .map(|(_, n)| n)
                .collect::<Vec<_>>(),
            ["ping_device", "frame_log", "app_version", "connect_device"]
        );
    }

    #[test]
    fn invoke_word_in_prose_is_not_a_call_site() {
        let src = "the bridge invoke rejects when no backend; unrelated(\"x\")";
        assert_eq!(invoked_commands(src), Vec::new());
    }

    #[test]
    fn unwired_elements_are_found_across_lines() {
        let src = "<button\n  type=\"button\"\n  onClick={() => go()}\n>\n</button>\n<button\n  type=\"button\"\n>dead</button>";
        let found = unwired_elements(src);
        assert_eq!(found.len(), 1);
        let (line, _) = found.first().cloned().expect("one dead button");
        assert_eq!(line, 6, "line of the dead <button>");
        let exempt = "<input disabled value=\"x\" />";
        assert_eq!(unwired_elements(exempt), Vec::new());
    }
}
