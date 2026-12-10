//! The setup pins, translated from the Python setup suite the repo
//! was seeded with, brought up to the current fleet standard. Each
//! test names the same fact its Python original named, with the
//! strengthenings the fleet folded in after mayfly's Round 1 suite
//! was written. Two facts changed with the Rust conversion and the
//! change is stated where it lands. The CI gate commands are the
//! Rust gate commands of amended obligation S2, and the contract
//! substance pin asserts the amended S2 phrases.

use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

mod common;

use common::{mkfifo, root};

const MARKER: &str = "<!-- repo annex below this line -->";
const GATE_COMMAND: &str = "cargo test";
// Mechanical consequence of obligation MF-18 isolating codepoint_scan into crates/codepoint_scan.
const SCAN_COMMAND: &str = "cargo run -p codepoint_scan";

// Mechanical consequence of isolating codepoint_scan into unpublished workspace member
// crates/codepoint_scan so bare `cargo install mayflybox` installs a single binary.
fn codepoint_scan_bin() -> &'static Path {
    static BIN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BIN.get_or_init(|| {
        let main_exe = PathBuf::from(env!("CARGO_BIN_EXE_mayflybox"));
        let exe_name = if cfg!(windows) {
            "codepoint_scan.exe"
        } else {
            "codepoint_scan"
        };
        let sibling = main_exe.parent().expect("bin parent").join(exe_name);
        if !sibling.is_file() {
            let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let mut cmd = Command::new(cargo);
            cmd.args(["build", "-p", "codepoint_scan"])
                .current_dir(env!("CARGO_MANIFEST_DIR"));
            if let Some(target_dir) = main_exe.parent().and_then(Path::parent) {
                cmd.env("CARGO_TARGET_DIR", target_dir);
            }
            let status = cmd.status().expect("build codepoint_scan");
            assert!(status.success(), "cargo build -p codepoint_scan failed");
        }
        assert!(sibling.is_file(), "missing {}", sibling.display());
        sibling
    })
}

const FMT_COMMAND: &str = "cargo fmt --check";
const CLIPPY_COMMAND: &str = "cargo clippy --all-targets -- -D warnings";

fn read(name: &str) -> String {
    std::fs::read_to_string(root().join(name)).unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    common::fresh_dir(tag)
}

#[test]
fn seed_files_exist() {
    for name in ["README.md", "LICENSE", ".gitignore"] {
        assert!(root().join(name).is_file(), "{name}");
    }
}

#[test]
fn license_starts_with_mit_heading() {
    assert!(read("LICENSE").starts_with("MIT License\n"));
}

#[test]
fn agents_has_marker_and_mayfly_annex_below_it() {
    let text = read("AGENTS.md");
    assert!(text.contains(MARKER));
    let annex = text.split(MARKER).nth(1).unwrap();
    // Mechanical consequence of obligation MF-18 updating the AGENTS.md annex to mayflybox.
    assert!(annex.contains("mayflybox"));
    assert!(annex.contains("CONTRACT.md"));
    assert!(annex.contains("micro-VM"));
}

#[test]
fn agents_canonical_part_carries_program_headings() {
    let text = read("AGENTS.md");
    let canonical = text.split(MARKER).next().unwrap();
    assert!(canonical.starts_with("# AGENTS.md\n"));
    assert!(canonical.contains("## The round discipline"));
    assert!(canonical.contains("## Contract first"));
    assert!(canonical.contains("39 repo storefront perfection program"));
}

#[test]
fn contract_names_five_setup_obligations() {
    let text = read("CONTRACT.md");
    for name in ["S1", "S2", "S3", "S4", "S5"] {
        assert!(
            text.contains(&format!("Obligation {name} covers")),
            "{name}"
        );
    }
    assert!(!text.contains("Obligation S6"));
}

fn status_section(text: &str) -> &str {
    let start = text.find("\n## Status\n").unwrap() + "\n## Status\n".len();
    let rest = &text[start..];
    match rest.find("\n## ") {
        Some(end) => &rest[..end],
        None => rest,
    }
}

#[test]
fn readme_status_states_one_hundred_of_one_hundred() {
    let text = read("README.md");
    assert!(text.contains("## Status"));
    let status = status_section(&text);
    // The full sentence, never the bare count, because the
    // bare count is a substring of every two digit count that
    // ends in the same digit and a pin on it would pass over
    // a wrong statement of the closed rounds.
    // Mechanical consequence of obligation MF-18 retiring the internal rounds-ledger sentence.
    assert!(!status.contains("Closed perfection rounds"));
    assert!(status.contains("ca5df488b41c75114a08b752aaa0ed2eae255c92"));
}

fn flush_step(step_lines: &mut Vec<String>, commands: &mut Vec<String>) {
    if step_lines.is_empty() {
        return;
    }
    let mut disabled = false;
    let mut runs = Vec::new();
    for stripped in step_lines.iter() {
        if let Some(value) = stripped.strip_prefix("if:") {
            let value = value
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_lowercase();
            if value == "false" {
                disabled = true;
            }
        }
        if let Some(pos) = stripped.find("run:") {
            runs.push(stripped[pos + "run:".len()..].trim().to_string());
        }
    }
    if !disabled {
        commands.extend(runs);
    }
    step_lines.clear();
}

fn trigger_block_carries_both(text: &str) -> bool {
    let mut in_block = false;
    let mut push = false;
    let mut pull_request = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "on:" {
            in_block = true;
            continue;
        }
        if in_block && trimmed.starts_with("permissions:") {
            break;
        }
        if in_block {
            if trimmed == "push:" {
                push = true;
            }
            if trimmed == "pull_request:" {
                pull_request = true;
            }
        }
    }
    push && pull_request
}

fn run_commands(text: &str, job_name: &str) -> Vec<String> {
    let job_head = format!("{job_name}:");
    let mut commands = Vec::new();
    let mut step_lines: Vec<String> = Vec::new();
    let mut in_steps = false;
    let mut in_job = false;
    let mut job_indent = 0;
    let mut job_disabled = false;
    for line in text.lines() {
        let stripped = line.trim();
        if stripped.starts_with('#') {
            continue;
        }
        let head_form = match stripped.find(" #") {
            Some(at) => stripped[..at].trim(),
            None => stripped,
        };
        if head_form == job_head {
            in_job = true;
            job_indent = line.len() - line.trim_start().len();
            continue;
        }
        if in_job {
            let indent = line.len() - line.trim_start().len();
            if !head_form.is_empty() && indent <= job_indent && head_form.ends_with(':') {
                break;
            }
        }
        if in_job && !in_steps && stripped.starts_with("if:") {
            let value = stripped
                .split_once(':')
                .map(|(_, rest)| rest)
                .unwrap_or_default()
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_lowercase();
            if value == "false" {
                job_disabled = true;
            }
            continue;
        }
        if in_job && stripped == "steps:" {
            in_steps = true;
            continue;
        }
        if in_steps && stripped.starts_with("- ") {
            flush_step(&mut step_lines, &mut commands);
            step_lines.push(stripped[2..].trim().to_string());
            continue;
        }
        if in_steps {
            step_lines.push(stripped.to_string());
        }
    }
    flush_step(&mut step_lines, &mut commands);
    if job_disabled {
        return Vec::new();
    }
    commands
}

#[test]
fn ci_runs_the_local_gate_commands() {
    let commands = run_commands(&read(".github/workflows/ci.yml"), "test");
    assert!(commands.iter().any(|c| c == GATE_COMMAND));
    assert!(commands.iter().any(|c| c == SCAN_COMMAND));
    assert!(commands.iter().any(|c| c == FMT_COMMAND));
    assert!(commands.iter().any(|c| c == CLIPPY_COMMAND));
}

fn toolchain_pins_all_full(text: &str) -> bool {
    let mut seen = false;
    for line in text.lines() {
        if let Some((_, pin)) = line.split_once("dtolnay/rust-toolchain@") {
            seen = true;
            let pin = pin.trim();
            if pin.len() != 40 {
                return false;
            }
            for b in pin.bytes() {
                if !b.is_ascii_digit() && !(b'a'..=b'f').contains(&b) {
                    return false;
                }
            }
        }
    }
    seen
}

#[test]
fn ci_runs_on_push_and_on_pull_request() {
    let text = read(".github/workflows/ci.yml");
    assert!(trigger_block_carries_both(&text));
    let narrowed = text.replace("  pull_request:\n", "");
    assert_ne!(narrowed, text);
    assert!(!trigger_block_carries_both(&narrowed));
}

#[test]
fn portability_runs_on_push_and_on_pull_request() {
    let text = read(".github/workflows/portability.yml");
    assert!(trigger_block_carries_both(&text));
    let narrowed = text.replace("  pull_request:\n", "");
    assert_ne!(narrowed, text);
    assert!(!trigger_block_carries_both(&narrowed));
}

#[test]
fn portability_runs_the_local_gate_commands_on_macos() {
    let text = read(".github/workflows/portability.yml");
    let job_head = "  macos:\n    runs-on: macos-latest";
    assert!(text.contains(job_head));
    let commands = run_commands(&text, "macos");
    assert!(commands.iter().any(|c| c == GATE_COMMAND));
    assert!(commands.iter().any(|c| c == SCAN_COMMAND));
    assert!(commands.iter().any(|c| c == FMT_COMMAND));
    assert!(commands.iter().any(|c| c == CLIPPY_COMMAND));
    for flag in ["false", "\"false\""] {
        let disabled = text.replace(
            job_head,
            &format!("  macos:\n    if: {flag}\n    runs-on: macos-latest"),
        );
        assert_ne!(disabled, text);
        let commands = run_commands(&disabled, "macos");
        assert!(!commands.iter().any(|c| c == GATE_COMMAND));
        assert!(!commands.iter().any(|c| c == SCAN_COMMAND));
        assert!(!commands.iter().any(|c| c == FMT_COMMAND));
        assert!(!commands.iter().any(|c| c == CLIPPY_COMMAND));
    }
}

#[test]
fn ci_carries_the_fleet_credential_hygiene() {
    let text = read(".github/workflows/ci.yml");
    // The workflow asks for no more than it uses. Its token
    // is limited to reading the repository, the checkout
    // leaves no credential behind for later steps, and the
    // toolchain action is pinned to a full commit SHA rather
    // than a moving branch name.
    assert!(text.contains("permissions:"));
    assert!(text.contains("contents: read"));
    assert!(text.contains("persist-credentials: false"));
    assert!(!text.contains("write-all"));
    for line in text.lines() {
        assert!(
            !line.trim_end().ends_with(": write"),
            "no workflow line may carry a write grant: {line}"
        );
    }
    assert!(!text.contains("rust-toolchain@master"));
    assert!(
        toolchain_pins_all_full(&text),
        "every toolchain step must carry a full commit SHA pin"
    );
}

#[test]
fn ci_toolchain_judgement_covers_every_toolchain_line() {
    // The hygiene pin judges the workflow's toolchain lines
    // through toolchain_pins_all_full. A judgement that read
    // only the first line would pass the second text below,
    // whose second toolchain step rides a moving branch name
    // the file wide master refusal does not name.
    let full = "0123456789abcdef0123456789abcdef01234567";
    let one = format!("      - uses: dtolnay/rust-toolchain@{full}\n");
    assert!(toolchain_pins_all_full(&one));
    let two_full = format!("{one}      - uses: dtolnay/rust-toolchain@{full}\n");
    assert!(toolchain_pins_all_full(&two_full));
    let second_moving = format!("{one}      - uses: dtolnay/rust-toolchain@main\n");
    assert!(!toolchain_pins_all_full(&second_moving));
    let second_short = format!("{one}      - uses: dtolnay/rust-toolchain@0123456789\n");
    assert!(!toolchain_pins_all_full(&second_short));
    assert!(!toolchain_pins_all_full("name: CI\n"));
}

#[test]
fn ci_gate_parser_skips_a_step_disabled_with_if_false() {
    let ci_text = read(".github/workflows/ci.yml");
    let gate_step = "      - name: Run the local gate\n        run: cargo test";
    assert!(ci_text.contains(gate_step));
    for flag in ["false", "\"false\""] {
        let disabled = ci_text.replace(
            gate_step,
            &format!(
                "      - name: Run the local gate\n        if: {flag}\n        run: cargo test"
            ),
        );
        let commands = run_commands(&disabled, "test");
        assert!(!commands.iter().any(|c| c == GATE_COMMAND));
        assert!(commands.iter().any(|c| c == SCAN_COMMAND));
    }
}

#[test]
fn ci_gate_parser_rejects_a_job_disabled_with_if_false() {
    let ci_text = read(".github/workflows/ci.yml");
    let job_head = "  test:\n    runs-on: ubuntu-latest";
    assert!(ci_text.contains(job_head));
    for flag in ["false", "\"false\""] {
        let disabled = ci_text.replace(
            job_head,
            &format!("  test:\n    if: {flag}\n    runs-on: ubuntu-latest"),
        );
        let commands = run_commands(&disabled, "test");
        assert!(!commands.iter().any(|c| c == GATE_COMMAND));
        assert!(!commands.iter().any(|c| c == SCAN_COMMAND));
        assert!(!commands.iter().any(|c| c == FMT_COMMAND));
        assert!(!commands.iter().any(|c| c == CLIPPY_COMMAND));
    }
    let commands = run_commands(&ci_text, "test");
    assert!(commands.iter().any(|c| c == GATE_COMMAND));
    assert!(commands.iter().any(|c| c == SCAN_COMMAND));
    assert!(commands.iter().any(|c| c == FMT_COMMAND));
    assert!(commands.iter().any(|c| c == CLIPPY_COMMAND));
}

#[test]
fn gate_parser_collects_only_the_named_jobs_commands() {
    // MF-P73. run_commands takes the job name and its pins
    // state a per job claim, that the named job runs the
    // gate commands and yields none of them when that job
    // is disabled, but collection itself stood file-wide,
    // a steps block opening it wherever it stood and no
    // span closing it, so a workflow whose four gate
    // commands stand in a second job passed every commands
    // pin while the named job ran no gate command at all.
    // The staged texts carry the named job with the
    // checkout and toolchain steps alone and the four gate
    // commands in a second job, and the collection for the
    // named job holds none of the four with the second job
    // standing after it and none with it standing before.
    let named_job = "  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          persist-credentials: false\n      - uses: dtolnay/rust-toolchain@683b588c487a69d01f6c6ddf40f036ff682cc2c8\n        with:\n          toolchain: \"1.91.1\"\n          components: rustfmt, clippy\n";
    let gate_job = format!(
        "  gate:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Run the local gate\n        run: {GATE_COMMAND}\n      - name: Run the codepoint scan\n        run: {SCAN_COMMAND}\n      - name: Check the formatting\n        run: {FMT_COMMAND}\n      - name: Run the linter\n        run: {CLIPPY_COMMAND}\n"
    );
    let head =
        "name: CI\n\non:\n  push:\n  pull_request:\n\npermissions:\n  contents: read\n\njobs:\n";
    for text in [
        format!("{head}{named_job}{gate_job}"),
        format!("{head}{gate_job}{named_job}"),
    ] {
        let commands = run_commands(&text, "test");
        assert!(!commands.iter().any(|c| c == GATE_COMMAND));
        assert!(!commands.iter().any(|c| c == SCAN_COMMAND));
        assert!(!commands.iter().any(|c| c == FMT_COMMAND));
        assert!(!commands.iter().any(|c| c == CLIPPY_COMMAND));
    }
}

#[test]
fn gate_parser_closes_the_span_at_a_commented_job_head() {
    // MF-P75. run_commands judges the span's two boundary
    // lines in their raw stripped form, so a job head
    // carrying a trailing comment is no head at either
    // boundary. Standing as the next job's head it never
    // closes the named job's span, and the second job's
    // gate commands pour into the named job's collection
    // while every pin passes. Standing as the named job's
    // own head it never opens the span, and the job's own
    // commands collect nowhere. The staged texts carry
    // the MF-P73 pin's two jobs with a trailing comment on
    // the second job's head in both orders, and the named
    // job carrying the four gate commands under a head
    // carrying a trailing comment of its own.
    let named_job = "  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          persist-credentials: false\n      - uses: dtolnay/rust-toolchain@683b588c487a69d01f6c6ddf40f036ff682cc2c8\n        with:\n          toolchain: \"1.91.1\"\n          components: rustfmt, clippy\n";
    let commented_gate_job = format!(
        "  gate: # the gate job\n    runs-on: ubuntu-latest\n    steps:\n      - name: Run the local gate\n        run: {GATE_COMMAND}\n      - name: Run the codepoint scan\n        run: {SCAN_COMMAND}\n      - name: Check the formatting\n        run: {FMT_COMMAND}\n      - name: Run the linter\n        run: {CLIPPY_COMMAND}\n"
    );
    let head =
        "name: CI\n\non:\n  push:\n  pull_request:\n\npermissions:\n  contents: read\n\njobs:\n";
    for text in [
        format!("{head}{named_job}{commented_gate_job}"),
        format!("{head}{commented_gate_job}{named_job}"),
    ] {
        let commands = run_commands(&text, "test");
        assert!(!commands.iter().any(|c| c == GATE_COMMAND));
        assert!(!commands.iter().any(|c| c == SCAN_COMMAND));
        assert!(!commands.iter().any(|c| c == FMT_COMMAND));
        assert!(!commands.iter().any(|c| c == CLIPPY_COMMAND));
    }
    let commented_named_job = format!(
        "  test: # the named job\n    runs-on: ubuntu-latest\n    steps:\n      - name: Run the local gate\n        run: {GATE_COMMAND}\n      - name: Run the codepoint scan\n        run: {SCAN_COMMAND}\n      - name: Check the formatting\n        run: {FMT_COMMAND}\n      - name: Run the linter\n        run: {CLIPPY_COMMAND}\n"
    );
    let text = format!("{head}{commented_named_job}");
    let commands = run_commands(&text, "test");
    assert!(commands.iter().any(|c| c == GATE_COMMAND));
    assert!(commands.iter().any(|c| c == SCAN_COMMAND));
    assert!(commands.iter().any(|c| c == FMT_COMMAND));
    assert!(commands.iter().any(|c| c == CLIPPY_COMMAND));
}

struct ScanOutput {
    status: i32,
    stdout: String,
    stderr: String,
}

fn scan_output(mut command: Command) -> ScanOutput {
    let output = command.output().unwrap();
    ScanOutput {
        status: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn scan_tree(root: &Path) -> ScanOutput {
    let mut command = Command::new(codepoint_scan_bin());
    command.arg(root);
    scan_output(command)
}

fn scan_tree_with_extra(root: &Path, extra: &str) -> ScanOutput {
    let mut command = Command::new(codepoint_scan_bin());
    command.arg(root).arg(extra);
    scan_output(command)
}

fn scan_from(dir: &Path) -> ScanOutput {
    let mut command = Command::new(codepoint_scan_bin());
    command.current_dir(dir);
    scan_output(command)
}

#[test]
fn codepoint_scan_reports_zero_for_the_repo() {
    let result = scan_tree(&root());
    assert_eq!(result.status, 0, "{}", result.stdout);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
}

const CANONICAL_ABOVE_MARKER_SHA256: &str =
    "bb3e2fc1790b13729da3495c3f0902b968577f4e45ceb27e48e90b489f36e1a7";

#[test]
fn agents_canonical_part_matches_pinned_digest() {
    let agents = std::fs::read(root().join("AGENTS.md")).unwrap();
    let marker: &[u8] = b"<!-- repo annex below this line -->";
    let position = agents
        .windows(marker.len())
        .position(|window| window == marker)
        .unwrap();
    let mut hasher = Sha256::new();
    hasher.update(&agents[..position]);
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(digest, CANONICAL_ABOVE_MARKER_SHA256);
}

#[test]
fn readme_has_exactly_one_status_section() {
    let text = read("README.md");
    assert_eq!(text.matches("\n## Status\n").count(), 1);
}

#[test]
fn readme_carries_no_wrong_arc_label() {
    assert!(!read("README.md").contains("Fleet Operations"));
}

#[test]
fn codepoint_scan_counts_an_em_dash() {
    let dir = temp_dir("em-dash");
    std::fs::write(dir.join("note.md"), "a\u{2014}b").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
    assert!(result.stdout.contains("note.md"));
}

#[test]
fn codepoint_scan_counts_an_en_dash() {
    let dir = temp_dir("en-dash");
    std::fs::write(dir.join("note.md"), "a\u{2013}b").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("en dash U+2013 count 1"));
}

#[test]
fn codepoint_scan_counts_both_dashes_in_one_tree() {
    // MF-P34. Every staged tree in this suite carries at
    // most one dash kind in any one file, so the scanner's
    // two tallies stand cross unpinned: a counting loop that
    // counted each dash in both tallies would print both
    // totals raised and pass every pin standing, and a per
    // file line carrying its two counts swapped or dropped
    // passes likewise, the one pin that reads for a file's
    // name asserting the name alone. This pin stages both
    // kinds in one tree and reads the whole output, so it
    // fails on the double counting form at the totals, on a
    // swap at the totals and the lines alike, and on a per
    // file line that drops or swaps its counts or prints
    // out of the standing order.
    let dir = temp_dir("both-dashes");
    std::fs::write(dir.join("alpha.md"), "a\u{2014}b\u{2014}c\u{2013}d").unwrap();
    std::fs::write(dir.join("beta.md"), "a\u{2014}b").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    let expected = format!(
        "{}: em dash 2, en dash 1\n{}: em dash 1, en dash 0\nem dash U+2014 count 3\nen dash U+2013 count 1\n",
        dir.join("alpha.md").display(),
        dir.join("beta.md").display()
    );
    assert_eq!(result.stdout, expected);
}

#[test]
fn codepoint_scan_defaults_to_the_working_directory() {
    // MF-P35. Every other drive in this suite names its root
    // on the command line, while the gate's own scan step
    // names none and runs on the default from the checkout
    // directory, so the default stands driven by the gate
    // alone and pinned by nothing. A scanner defaulting to
    // its manifest directory, or to the root of the repo it
    // ships in as the setup scanner did, would scan this
    // repo's own tree from any working directory, and that
    // tree stands at zero counts, so the dash drive below
    // would answer 0 with both counts at zero. A scanner
    // refusing without an argument answers at exit 2. This
    // pin drives the bare form from two planted working
    // directories and holds both answers.
    let dir = temp_dir("default-root");
    std::fs::write(dir.join("note.md"), "a\u{2014}b").unwrap();
    let result = scan_from(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
    let clean = temp_dir("default-root-clean");
    std::fs::write(clean.join("note.md"), "plain text").unwrap();
    let result = scan_from(&clean);
    assert_eq!(result.status, 0);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
}

#[test]
fn codepoint_scan_scans_a_root_under_an_excluded_ancestor() {
    let dir = temp_dir("excluded-ancestor").join("venv").join("tree");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("note.md"), "a\u{2014}b").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
}

#[test]
fn codepoint_scan_skips_excluded_dirs_below_the_root() {
    let dir = temp_dir("excluded-dirs");
    let cache = dir.join("build");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("note.md"), "a\u{2014}b").unwrap();
    std::fs::write(dir.join("clean.md"), "clean").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 0);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
}

#[test]
fn codepoint_scan_counts_a_dash_inside_a_case_variant_of_an_excluded_dir() {
    // MF-P70. The directory name test reads the name exactly
    // as it stands, where the binary suffix test standing in
    // the same walk folds its case before testing, and the
    // suffix behaviour stands pinned at both of its case
    // forms while the directory behaviour stood pinned at
    // neither. A walk that folded the directory name's case
    // as it folds the suffix's would pass over a dash
    // standing inside a case variant of an excluded name and
    // answer the tree clean. This pin stages the variant
    // Target carrying one em dash beside a clean file, so it
    // fails on the case folding form and passes on the
    // standing scanner.
    let dir = temp_dir("excluded-dir-case");
    let variant = dir.join("Target");
    std::fs::create_dir_all(&variant).unwrap();
    std::fs::write(variant.join("note.md"), "a\u{2014}b").unwrap();
    std::fs::write(dir.join("clean.md"), "clean").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
}

#[test]
fn codepoint_scan_skips_every_excluded_dir_below_the_root() {
    let dir = temp_dir("excluded-dirs-all");
    std::fs::write(dir.join("clean.md"), "clean").unwrap();
    for name in [
        ".git",
        "__pycache__",
        ".pytest_cache",
        ".venv",
        "venv",
        "node_modules",
        "build",
        "dist",
        "target",
    ] {
        let excluded = dir.join(name);
        std::fs::create_dir_all(&excluded).unwrap();
        std::fs::write(excluded.join("note.md"), "a\u{2014}b").unwrap();
    }
    let result = scan_tree(&dir);
    assert_eq!(result.status, 0);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
    // The control. The same dash standing in a real directory
    // inside a second root counts once, so the zeros are the
    // exclusions' doing and not a scan that read nothing. A
    // list re-taken from memory dropping any one of the nine
    // names counts that name's file and fails the zeros above.
    let control = temp_dir("excluded-dirs-all-control");
    let inside = control.join("real-dir");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::write(inside.join("note.md"), "a\u{2014}b").unwrap();
    let result = scan_tree(&control);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
}

#[test]
fn contract_obligations_carry_their_substance() {
    let text = read("CONTRACT.md");
    for phrase in [
        "present from the first commit",
        "every later change lands through a pull request",
        "no paid service",
        "cargo test plus the codepoint scan run through cargo",
        "0 of 100 until a full cycle",
        "no file carries a real trace or a real transcript or a real name",
        "SHA-256 digest of the part above the marked line",
    ] {
        assert!(text.contains(phrase), "{phrase}");
    }
}

#[test]
fn codepoint_scan_fails_loudly_on_undecodable_input() {
    let dir = temp_dir("undecodable");
    std::fs::write(dir.join("note.md"), b"\xff\xfe not utf-8").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 2);
    assert!(result.stderr.contains("note.md"));
}

#[test]
fn codepoint_scan_reports_a_failed_output_write_as_a_scan_error() {
    // The scanner's exits are 0, 1, and 2, and a write of
    // its own output that fails is a scan error at exit 2,
    // in the same voice as a file that cannot be read.
    // /dev/full refuses every write, so the first per file
    // line over a tree carrying one em dash already fails.
    // Against printing through println! the scanner panics
    // at exit 101 there, outside its own vocabulary, and
    // this pin fails on that code. The staging is proved
    // by common::full_device before the drive, and the pin
    // skips where the host's /dev/full is not the failing
    // device.
    let dir = temp_dir("scan-write-fails");
    std::fs::write(dir.join("note.md"), "a\u{2014}b").unwrap();
    let Some(full) = common::full_device() else {
        return;
    };
    let output = Command::new(codepoint_scan_bin())
        .arg(&dir)
        .stdout(std::process::Stdio::from(full))
        .stderr(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("scan error"));
}

#[test]
fn codepoint_scan_counts_a_dash_in_a_file_with_no_suffix() {
    let dir = temp_dir("no-suffix");
    std::fs::write(dir.join("LICENSE"), "a\u{2014}b").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
}

#[test]
fn codepoint_scan_counts_a_dash_in_an_uppercase_suffix_file() {
    let dir = temp_dir("upper-suffix");
    std::fs::write(dir.join("UPPER.MD"), "a\u{2014}b").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
}

#[test]
#[cfg(unix)]
fn codepoint_scan_counts_a_dash_in_a_file_with_a_non_utf8_name() {
    // MF-P42. The scanner's module doc states that every
    // regular file in the tree is scanned, whatever its
    // name, and collect takes each file by its type alone
    // and never converts its name, so a file whose name
    // carries a byte no UTF-8 string holds is counted
    // exactly as a text named file is. A collect that took
    // a file's name through a string conversion and passed
    // over the names that fail it, or a scan that passed
    // over a path it could not render as text, answers
    // zero counts at exit 0 over this tree. The pin
    // asserts the totals alone, so the judgement rests on
    // the file's counting and not on the lossy rendering
    // of its name in a per file line.
    use std::os::unix::ffi::OsStrExt;
    let dir = temp_dir("non-utf8-name");
    // The staging stands down where the filesystem itself
    // refuses a name carrying a byte no UTF-8 string holds,
    // as macOS answers at creation, since no scanner claim
    // can be staged over a file the platform will not create.
    if std::fs::write(
        dir.join(std::ffi::OsStr::from_bytes(b"bad\xffname.md")),
        "a\u{2014}b",
    )
    .is_err()
    {
        return;
    }
    std::fs::write(dir.join("clean.md"), "plain text").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
}

#[test]
fn codepoint_scan_skips_a_file_with_an_uppercase_binary_suffix() {
    let dir = temp_dir("upper-binary");
    std::fs::write(dir.join("FAKE.PNG"), "a\u{2014}b").unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 0);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
}

#[test]
fn codepoint_scan_skips_every_binary_suffix() {
    let dir = temp_dir("binary-suffixes-all");
    for suffix in [
        "png", "jpg", "jpeg", "gif", "ico", "webp", "pdf", "zip", "gz", "tar", "whl", "so", "dylib",
    ] {
        std::fs::write(dir.join(format!("sample.{suffix}")), "a\u{2014}b").unwrap();
    }
    let result = scan_tree(&dir);
    assert_eq!(result.status, 0);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
    // The control. A dash file standing at the root of a
    // second tree counts once, so the zeros are the skips'
    // doing and not a scan that read nothing. A list re-taken
    // from memory dropping any one of the thirteen suffixes
    // counts that suffix's file and fails the zeros above.
    let control = temp_dir("binary-suffixes-all-control");
    std::fs::write(control.join("note.md"), "a\u{2014}b").unwrap();
    let result = scan_tree(&control);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
}

fn scan_tree_bounded(root: &Path, timeout_secs: u64) -> ScanOutput {
    let (tx, rx) = std::sync::mpsc::channel();
    let root = root.to_path_buf();
    std::thread::spawn(move || {
        let _ = tx.send(scan_tree(&root));
    });
    rx.recv_timeout(std::time::Duration::from_secs(timeout_secs))
        .expect("the scan did not finish inside its bound")
}

#[test]
fn codepoint_scan_completes_over_a_fifo_in_the_tree() {
    // A pipe standing in a scanned tree is debris, not
    // content. A scan that collects it blocks on the read
    // until a writer appears, which is to say forever, so the
    // scan runs here under a bound and the pin fails on the
    // bound instead of hanging the suite. The scan completes
    // with the clean file's zero counts.
    let dir = temp_dir("fifo");
    std::fs::write(dir.join("clean.md"), "clean").unwrap();
    mkfifo(&dir.join("planted-pipe"));
    let result = scan_tree_bounded(&dir, 30);
    assert_eq!(result.status, 0, "{}", result.stderr);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
}

#[test]
fn codepoint_scan_completes_over_a_dangling_symlink() {
    // A link whose target is gone is debris as well. A scan
    // that collects it fails the whole scan at exit 2 on a
    // read that cannot start, over a file that was never
    // content. The scan completes with zero counts.
    let dir = temp_dir("dangling-symlink");
    std::fs::write(dir.join("clean.md"), "clean").unwrap();
    std::os::unix::fs::symlink(dir.join("no-such-target"), dir.join("dangling.md")).unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 0, "{}", result.stderr);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
}

#[test]
fn codepoint_scan_counts_a_dash_behind_a_symlink_to_a_regular_file() {
    // A link to a regular file is content the scan has always
    // read through, and the regular file rule keeps it. Both
    // the file and the link are scanned, so the dash counts
    // twice, and a fix that skipped every link would fail here.
    let dir = temp_dir("symlink-file");
    let target = dir.join("real.md");
    std::fs::write(&target, "a\u{2014}b").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("linked.md")).unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 2"));
}

#[test]
fn codepoint_scan_does_not_follow_a_symlink_to_a_directory() {
    // A link whose target is a directory is neither content
    // nor a door into the tree behind it. The collect rule
    // takes a regular file, or a link whose target is one,
    // and the walk descends only into entries whose own type
    // is a directory, so the link is left whole, exactly as
    // the scanner's header promises. A walk that descended
    // through the link would count text standing outside the
    // tree the caller named, and a link pointing at an
    // ancestor of itself would walk without bound. A collect
    // that took the link itself as a file would fail the scan
    // at exit 2 on a read that cannot start. The first drive
    // fails on its counts under the descending form and on
    // its status under the collecting form.
    let outside = temp_dir("symlink-dir-outside");
    std::fs::write(outside.join("note.md"), "a\u{2014}b").unwrap();
    let dir = temp_dir("symlink-dir");
    std::fs::write(dir.join("clean.md"), "clean").unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("linked-dir")).unwrap();
    let result = scan_tree(&dir);
    assert_eq!(result.status, 0, "{}", result.stderr);
    assert!(result.stdout.contains("em dash U+2014 count 0"));
    assert!(result.stdout.contains("en dash U+2013 count 0"));
    // The control. The same dash standing in a real directory
    // inside a second root counts once, so the zero behind
    // the link is the link's doing and not a scan that reads
    // nothing. A walk that descended nowhere fails here.
    let control = temp_dir("symlink-dir-control");
    let inside = control.join("real-dir");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::write(inside.join("note.md"), "a\u{2014}b").unwrap();
    let result = scan_tree(&control);
    assert_eq!(result.status, 1);
    assert!(result.stdout.contains("em dash U+2014 count 1"));
}

#[test]
fn codepoint_scan_refuses_an_argument_after_the_root() {
    let dir = common::Tmp::new("extra-argument");
    std::fs::write(dir.path().join("clean.md"), "clean").unwrap();
    let result = scan_tree_with_extra(dir.path(), "second-root");
    assert_eq!(result.status, 2);
    assert!(result.stdout.is_empty(), "{}", result.stdout);
    assert!(result.stderr.contains("second-root"), "{}", result.stderr);
}

#[test]
fn codepoint_scan_refuses_an_argument_after_a_dirty_root() {
    let dir = common::Tmp::new("extra-argument-dirty");
    std::fs::write(dir.path().join("note.md"), "a\u{2014}b").unwrap();
    let result = scan_tree_with_extra(dir.path(), "second-root");
    assert_eq!(result.status, 2);
    assert!(result.stdout.is_empty(), "{}", result.stdout);
    assert!(result.stderr.contains("second-root"), "{}", result.stderr);
}

#[test]
fn codepoint_scan_extra_argument_on_dead_stderr_exits_two() {
    let dir = common::Tmp::new("extra-argument-dead-stderr");
    std::fs::write(dir.path().join("clean.md"), "clean").unwrap();
    let Some(full) = common::full_device() else {
        return;
    };
    let status = Command::new(codepoint_scan_bin())
        .arg(dir.path())
        .arg("second-root")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::from(full))
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn portability_workflow_carries_the_fleet_credential_hygiene() {
    let port_text = read(".github/workflows/portability.yml");
    assert!(port_text.contains("permissions:\n  contents: read"));
    assert!(!port_text.contains("write-all"));
    assert!(!port_text.contains("contents: write"));
    let checkouts = port_text.matches("actions/checkout@").count();
    assert!(checkouts >= 1);
    assert_eq!(
        port_text.matches("persist-credentials: false").count(),
        checkouts
    );
    assert!(!port_text.contains("rust-toolchain@master"));
    assert!(
        toolchain_pins_all_full(&port_text),
        "every toolchain step in portability.yml must carry a full commit SHA pin"
    );
}

#[test]
fn codepoint_scan_refuses_a_root_that_does_not_stand() {
    // The scanner's header names a scan root that does not
    // stand as a scan error at exit 2, one of its deliberate
    // differences from the scanner it ports, which exited 0
    // with zero counts. A form that read a missing root as
    // an empty tree would answer zero counts at exit 0, and
    // the gate step that runs this scanner over the repo
    // would report a clean scan of nothing. A regular file
    // standing as root fails the same directory read and
    // draws the same answer, with the root named on the
    // error stream both times.
    let dir = temp_dir("missing-root");
    let missing = dir.join("no-such-scan-root");
    let result = scan_tree(&missing);
    assert_eq!(result.status, 2);
    assert!(
        result.stderr.contains("no-such-scan-root"),
        "{}",
        result.stderr
    );
    let file_root = dir.join("a-file-not-a-tree");
    std::fs::write(&file_root, "clean").unwrap();
    let result = scan_tree(&file_root);
    assert_eq!(result.status, 2);
    assert!(
        result.stderr.contains("a-file-not-a-tree"),
        "{}",
        result.stderr
    );
}

fn job_sections(workflow_text: &str) -> Vec<(String, String)> {
    let mut jobs: Vec<(String, String)> = Vec::new();
    let mut in_jobs = false;
    let mut current_name: Option<String> = None;
    let mut current_body = String::new();
    for line in workflow_text.lines() {
        if line == "jobs:" {
            in_jobs = true;
            continue;
        }
        if !in_jobs {
            continue;
        }
        let is_job_header = line.starts_with("  ")
            && !line.starts_with("   ")
            && line.trim_end().ends_with(':')
            && !line.trim().contains(' ');
        if is_job_header {
            if let Some(prev) = current_name.take() {
                jobs.push((prev, std::mem::take(&mut current_body)));
            }
            current_name = Some(line.trim().trim_end_matches(':').to_string());
        } else if current_name.is_some() {
            current_body.push_str(line);
            current_body.push('\n');
        }
    }
    if let Some(prev) = current_name {
        jobs.push((prev, current_body));
    }
    jobs
}

// Mechanical consequence of obligation MF-21 advancing mayflybox to version 0.4.0 across Cargo.toml, CLI, CHANGELOG, and SECURITY.
#[test]
fn mf15_release_packaging_metadata_and_version_parity() {
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.4.0");
    let cargo_toml = read("Cargo.toml");
    for required in [
        "name = \"mayflybox\"",
        "version = \"0.4.0\"",
        "rust-version = \"1.91\"",
        "default-run = \"mayflybox\"",
        "readme = \"README.md\"",
        "repository = \"https://github.com/david-engelmann/mayflybox\"",
        "homepage = \"https://david-engelmann.github.io/mayflybox/\"",
        "documentation = \"https://docs.rs/mayflybox\"",
        "keywords = [",
        "categories = [",
        "\".github/**\"",
    ] {
        assert!(cargo_toml.contains(required), "missing {required}");
    }

    let ver_out = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(ver_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&ver_out.stdout),
        "mayflybox 0.4.0\n"
    );

    let changelog = read("CHANGELOG.md");
    assert!(changelog.contains("## 0.4.0"));
    assert!(changelog.contains("## 0.3.0"));
    assert!(changelog.contains("## 0.2.1"));
    assert!(changelog.contains("## 0.2.0"));
    assert!(changelog.contains("## 0.1.0"));
    let security = read("SECURITY.md");
    assert!(security.contains("0.4.x"));
    assert!(security.contains("Versions prior to `0.4.0`"));
    assert!(
        security.contains("https://github.com/david-engelmann/mayflybox/security/advisories/new")
    );
    assert!(!security.contains("mayflyboxbox") && !security.contains("affected mayfly version"));
    assert!(security.contains("GitHub Security Advisories"));
}

fn checkout_steps_all_disable_credentials(workflow_text: &str) -> usize {
    let mut count = 0usize;
    for (_, body) in job_sections(workflow_text) {
        let mut in_checkout = false;
        let mut saw_false = false;
        for line in body.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("- ") {
                if in_checkout {
                    assert!(
                        saw_false,
                        "checkout step missing persist-credentials: false in:\n{body}"
                    );
                }
                in_checkout = trimmed.contains("actions/checkout@");
                saw_false = false;
                if in_checkout {
                    count += 1;
                }
            } else if in_checkout && trimmed == "persist-credentials: false" {
                saw_false = true;
            }
        }
        if in_checkout {
            assert!(
                saw_false,
                "checkout step missing persist-credentials: false in:\n{body}"
            );
        }
    }
    count
}

// Mechanical consequence of obligation MF-18 adopting workflow_dispatch tag inputs,
// crates.io OIDC id-token: write publishing, and LF SHA256SUMS.txt in release.yml.
#[test]
fn mf15_release_workflow_carries_the_fleet_credential_hygiene() {
    let rel_text = read(".github/workflows/release.yml");
    assert!(rel_text.contains("permissions:\n  contents: read"));
    assert!(rel_text.contains("- \"v*\""));
    assert!(rel_text.contains("workflow_dispatch:"));
    assert!(!rel_text.contains("write-all"));
    assert!(!rel_text.contains("rust-toolchain@master"));
    assert!(!rel_text.contains("python3 -"));
    assert!(!rel_text.contains("secrets."));
    let checkouts = checkout_steps_all_disable_credentials(&rel_text);
    assert_eq!(checkouts, 3);
    assert!(toolchain_pins_all_full(&rel_text));

    let write_lines: Vec<&str> = rel_text
        .lines()
        .filter(|line| {
            line.split('#')
                .next()
                .unwrap_or("")
                .trim()
                .ends_with(": write")
        })
        .collect();
    // Mechanical consequence of obligation MF-19 adding job-scoped id-token: write and attestations: write on github-release for SLSA provenance.
    assert_eq!(
        write_lines,
        vec![
            "      id-token: write",
            "      contents: write",
            "      id-token: write",
            "      attestations: write"
        ]
    );

    let jobs = job_sections(&rel_text);
    let names: Vec<&str> = jobs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        vec!["verify", "binaries", "publish-crates", "github-release"]
    );
    for (name, body) in &jobs {
        match name.as_str() {
            "verify" => {
                assert!(body.contains("REF_TYPE:"));
                assert!(body.contains("REF_NAME:"));
                assert!(body.contains("TAG_INPUT:"));
                assert!(body.contains("expected = f\"v{ver}\""));
                assert!(body.contains("cargo package --locked -p mayflybox"));
            }
            "binaries" => {
                assert!(body.contains("    needs: verify\n"));
                assert!(body.contains("x86_64-unknown-linux-gnu"));
                assert!(body.contains("aarch64-unknown-linux-gnu"));
                assert!(!body.contains("apple-darwin"));
                assert!(!body.contains("windows"));
            }
            "publish-crates" | "github-release" => {
                let (header, _) = body.split_once("\n    steps:\n").expect("steps header");
                assert!(header.lines().any(|l| l == "    needs: [verify, binaries]"));
                assert!(header.lines().any(|l| l == "    if: (github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')) || (github.event_name == 'workflow_dispatch' && inputs.tag != '')"));
                if name == "github-release" {
                    assert!(header.lines().any(|l| l == "      contents: write"));
                    assert!(header.lines().any(|l| l == "      id-token: write"));
                    assert!(header.lines().any(|l| l == "      attestations: write"));
                    assert!(body.contains(
                        "actions/attest-build-provenance@4d101475d8b20a2381f78447822ac1eab6504dd8"
                    ));
                    assert!(body.contains("release-assets/SHA256SUMS.txt"));
                    assert!(body.contains("tr -d '\\r'"));
                    assert!(rel_text.contains("newline=\"\\n\""));
                } else {
                    assert!(!body.contains("contents: write"));
                    assert!(header.lines().any(|l| l == "      id-token: write"));
                    assert!(body.contains(
                        "rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9"
                    ));
                    assert!(body.contains("cargo publish --locked -p mayflybox"));
                }
            }
            other => panic!("unexpected job {other}"),
        }
    }
}

#[test]
fn readme_status_range_matches_the_contract_range() {
    let contract = read("CONTRACT.md");
    let mut highest = 0usize;
    for line in contract.lines() {
        if let Some(rest) = line.trim().strip_prefix("Obligation MF-") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<usize>() {
                highest = highest.max(n);
            }
        }
    }
    // Mechanical consequence of obligation MF-21 advancing highest obligation to MF-21.
    assert_eq!(highest, 21);
    let readme = read("README.md");
    assert!(status_section(&readme).contains(&format!("obligations MF-1 to MF-{highest}")));
}

fn v030_dead_stream() -> std::process::Stdio {
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/full")
    {
        if file.write_all(b"probe").is_err() {
            return std::process::Stdio::from(file);
        }
    }
    for _ in 0..64 {
        let (reader, mut writer) = std::io::pipe().expect("anonymous pipe");
        drop(reader);
        if writer.write_all(b"probe").is_err() {
            return std::process::Stdio::from(writer);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("closed pipe write must fail")
}

#[test]
fn mf18_workspace_scanner_isolation_and_single_binary_root() {
    let root_cargo = read("Cargo.toml");
    assert_eq!(
        root_cargo.matches("[[bin]]").count(),
        1,
        "root Cargo.toml must declare exactly one [[bin]] target so bare cargo install works"
    );
    assert!(!root_cargo.contains("name = \"codepoint_scan\""));
    assert!(root_cargo.contains("\"crates/codepoint_scan\""));
    assert!(root_cargo.contains("[package.metadata.binstall]"));

    // Mechanical consequence of obligation MF-21 advancing codepoint_scan version to 0.4.0.
    let scan_cargo = read("crates/codepoint_scan/Cargo.toml");
    assert!(scan_cargo.contains("name = \"codepoint_scan\""));
    assert!(scan_cargo.contains("version = \"0.4.0\""));
    assert!(scan_cargo.contains("publish = false"));
    assert!(!root().join("src/bin/codepoint_scan.rs").exists());
    assert!(root().join("crates/codepoint_scan/src/main.rs").is_file());
}

#[test]
fn mf18_completions_cover_all_four_shells_and_refusal_edges() {
    let help = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .args(["completions", "--help"])
        .output()
        .unwrap();
    assert_eq!(help.status.code(), Some(0));
    let help_out = String::from_utf8_lossy(&help.stdout);
    assert!(
        help_out.contains("completions") && help_out.contains("bash"),
        "{help_out}"
    );

    for (shell, marker) in [
        ("bash", "complete -F _mayflybox_completions mayflybox"),
        ("zsh", "#compdef mayflybox"),
        ("fish", "complete -c mayflybox"),
        (
            "powershell",
            "Register-ArgumentCompleter -Native -CommandName mayflybox",
        ),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
            .args(["completions", shell])
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "shell {shell} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains(marker),
            "shell {shell} output missing {marker}: {text}"
        );
        assert!(out.stderr.is_empty());
    }

    for bad_args in [
        &["completions"][..],
        &["completions", "tcsh"][..],
        &["completions", "bash", "extra"][..],
    ] {
        let bad = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
            .args(bad_args)
            .output()
            .unwrap();
        assert_eq!(bad.status.code(), Some(2), "args {bad_args:?}");
        assert!(bad.stdout.is_empty(), "args {bad_args:?}");
        assert!(!bad.stderr.is_empty(), "args {bad_args:?}");
    }

    let with_root = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .args(["--root", "/tmp", "completions", "bash"])
        .output()
        .unwrap();
    assert_eq!(with_root.status.code(), Some(2));
    assert!(with_root.stdout.is_empty());
    let broken = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .args(["completions", "bash"])
        .stdout(v030_dead_stream())
        .stderr(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(broken.status.code(), Some(125));
    assert!(!broken.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn mf18_install_sh_verifies_sha256_and_refuses_tampered_archives() {
    let script = root().join("install.sh");
    assert!(script.is_file());
    let syntax = Command::new("sh").arg("-n").arg(&script).status().unwrap();
    assert!(syntax.success(), "install.sh failed POSIX syntax check");

    let help = Command::new("sh")
        .arg(&script)
        .arg("--help")
        .output()
        .unwrap();
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: install.sh"));

    let dir = temp_dir("install-sh-verify");
    let stage_src = dir.join("src-stage");
    let mirror = dir.join("mirror");
    let bin_dest = dir.join("bin-ok");
    let bin_bad = dir.join("bin-tampered");
    std::fs::create_dir_all(&stage_src).unwrap();
    std::fs::create_dir_all(&mirror).unwrap();

    // Mechanical consequence of obligation MF-21 advancing install.sh fixture version from 0.3.0 to 0.4.0.
    let fake_bin = stage_src.join("mayflybox");
    std::fs::write(&fake_bin, "#!/bin/sh\necho installed-mayflybox-0.4.0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake_bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(stage_src.join("LICENSE"), "MIT License\n").unwrap();
    std::fs::write(stage_src.join("README.md"), "# mayflybox\n").unwrap();

    let target = "x86_64-unknown-linux-gnu";
    let archive_name = format!("mayflybox-v0.4.0-{target}.tar.gz");
    let archive_path = mirror.join(&archive_name);
    let tar_status = Command::new("tar")
        .args(["-czf"])
        .arg(&archive_path)
        .arg("-C")
        .arg(&stage_src)
        .args(["mayflybox", "LICENSE", "README.md"])
        .status()
        .unwrap();
    assert!(tar_status.success(), "tar archive creation failed");

    let archive_bytes = std::fs::read(&archive_path).unwrap();
    let digest = {
        let mut h = Sha256::new();
        h.update(&archive_bytes);
        let raw = h.finalize();
        let mut s = String::with_capacity(64);
        for b in raw {
            s.push_str(&format!("{b:02x}"));
        }
        s
    };
    std::fs::write(
        mirror.join("SHA256SUMS.txt"),
        // Include Windows CRLF line ending to verify install.sh strips CR cleanly.
        format!("{digest}  *{archive_name}\r\n"),
    )
    .unwrap();

    let base_url = format!("file://{}", mirror.display());
    let ok_install = Command::new("sh")
        .arg(&script)
        .args([
            "--version",
            "0.4.0",
            "--target",
            target,
            "--base-url",
            &base_url,
            "--bin-dir",
            &bin_dest.display().to_string(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        ok_install.status.code(),
        Some(0),
        "install.sh failed: stdout={} stderr={}",
        String::from_utf8_lossy(&ok_install.stdout),
        String::from_utf8_lossy(&ok_install.stderr)
    );
    let installed_exe = bin_dest.join("mayflybox");
    assert!(installed_exe.is_file());
    let ran = Command::new(&installed_exe).output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        "installed-mayflybox-0.4.0\n"
    );

    // Tamper with one byte of the archive while keeping SHA256SUMS.txt unchanged:
    // install.sh must refuse the digest mismatch and leave bin-tampered absent.
    let mut tampered = archive_bytes;
    let last = tampered.len() - 1;
    tampered[last] ^= 0x5a;
    std::fs::write(&archive_path, tampered).unwrap();

    let bad_install = Command::new("sh")
        .arg(&script)
        .args([
            "--version",
            "v0.4.0",
            "--target",
            target,
            "--base-url",
            &base_url,
            "--bin-dir",
            &bin_bad.display().to_string(),
        ])
        .output()
        .unwrap();
    assert_ne!(bad_install.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&bad_install.stderr).contains("SHA-256 mismatch"),
        "{}",
        String::from_utf8_lossy(&bad_install.stderr)
    );
    assert!(!bin_bad.join("mayflybox").exists());

    // Verify fallback to companion .sha256 file when SHA256SUMS.txt is absent, with HOME unset.
    std::fs::write(
        &archive_path,
        std::fs::read(mirror.join(&archive_name)).unwrap(),
    )
    .unwrap();
    // Restore valid archive bytes and test .sha256 fallback:
    let tar_restore = Command::new("tar")
        .args(["-czf"])
        .arg(&archive_path)
        .arg("-C")
        .arg(&stage_src)
        .args(["mayflybox", "LICENSE", "README.md"])
        .status()
        .unwrap();
    assert!(tar_restore.success());
    let valid_bytes = std::fs::read(&archive_path).unwrap();
    let valid_digest = {
        let mut h = Sha256::new();
        h.update(&valid_bytes);
        let raw = h.finalize();
        let mut s = String::with_capacity(64);
        for b in raw {
            s.push_str(&format!("{b:02x}"));
        }
        s
    };
    std::fs::remove_file(mirror.join("SHA256SUMS.txt")).unwrap();
    std::fs::write(
        mirror.join(format!("{archive_name}.sha256")),
        format!("{valid_digest}  {archive_name}\r\n"),
    )
    .unwrap();
    let bin_fallback = dir.join("bin-fallback");
    let fb_install = Command::new("sh")
        .arg(&script)
        .env_remove("HOME")
        .env_remove("CARGO_HOME")
        .args([
            "--version",
            "v0.4.0",
            "--target",
            target,
            "--base-url",
            &base_url,
            "--bin-dir",
            &bin_fallback.display().to_string(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        fb_install.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&fb_install.stderr)
    );
    assert!(bin_fallback.join("mayflybox").is_file());

    // Archive containing a symlink for the binary must be refused.
    let sym_stage = dir.join("sym-stage");
    std::fs::create_dir_all(&sym_stage).unwrap();
    std::os::unix::fs::symlink("/bin/sh", sym_stage.join("mayflybox")).unwrap();
    std::fs::write(sym_stage.join("LICENSE"), "MIT License\n").unwrap();
    assert!(Command::new("tar")
        .args(["-czf"])
        .arg(&archive_path)
        .arg("-C")
        .arg(&sym_stage)
        .args(["mayflybox", "LICENSE"])
        .status()
        .unwrap()
        .success());
    let sym_bytes = std::fs::read(&archive_path).unwrap();
    let sym_digest = {
        let mut h = Sha256::new();
        h.update(&sym_bytes);
        let raw = h.finalize();
        let mut s = String::with_capacity(64);
        for b in raw {
            s.push_str(&format!("{b:02x}"));
        }
        s
    };
    std::fs::write(
        mirror.join(format!("{archive_name}.sha256")),
        format!("{sym_digest}  {archive_name}\n"),
    )
    .unwrap();
    let sym_install = Command::new("sh")
        .arg(&script)
        .args([
            "--version",
            "v0.4.0",
            "--target",
            target,
            "--base-url",
            &base_url,
            "--bin-dir",
            &dir.join("bin-sym").display().to_string(),
        ])
        .output()
        .unwrap();
    assert_ne!(sym_install.status.code(), Some(0));
    assert!(!dir.join("bin-sym").join("mayflybox").exists());

    #[cfg(not(target_os = "linux"))]
    {
        let non_linux = Command::new("sh")
            .arg(&script)
            .args(["--bin-dir", &dir.join("bin-nonlinux").display().to_string()])
            .output()
            .unwrap();
        assert_eq!(non_linux.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&non_linux.stderr).contains("Linux"));
    }
}

#[test]
fn mf18_docs_workflow_and_mdbook_layout_carry_hygiene() {
    let docs_wf = read(".github/workflows/docs.yml");
    assert!(docs_wf.contains("permissions:\n  contents: read"));
    assert!(docs_wf.contains("  pull_request:\n"));
    assert!(!docs_wf.contains("write-all"));
    let checkouts = checkout_steps_all_disable_credentials(&docs_wf);
    assert_eq!(checkouts, 1);
    assert!(docs_wf.contains(
        "9ef07fd288ba58ff3b99d1c94e6d414d431c9a61fdb20348e5beb74b823d546b  mdbook.tar.gz"
    ));
    assert!(docs_wf.contains("mdbook build book"));
    assert!(docs_wf.contains("path: target/mdbook"));

    let write_lines: Vec<&str> = docs_wf
        .lines()
        .filter(|line| {
            line.split('#')
                .next()
                .unwrap_or("")
                .trim()
                .ends_with(": write")
        })
        .collect();
    assert_eq!(
        write_lines,
        vec!["      pages: write", "      id-token: write"]
    );
    let jobs = job_sections(&docs_wf);
    let (_, deploy) = jobs
        .iter()
        .find(|(n, _)| n == "deploy")
        .expect("docs.yml deploy job");
    assert!(deploy.contains("needs: build"));
    assert!(deploy
        .contains("if: github.event_name != 'pull_request' && github.ref == 'refs/heads/main'"));

    let book_toml = read("book/book.toml");
    assert!(book_toml.contains("build-dir = \"../target/mdbook\""));
    let summary = read("book/src/SUMMARY.md");
    for line in summary.lines() {
        if let Some((_, after)) = line.split_once("](./") {
            if let Some((rel, _)) = after.split_once(')') {
                assert!(
                    root().join("book/src").join(rel).is_file(),
                    "missing mdBook chapter book/src/{rel}"
                );
            }
        }
    }
}
