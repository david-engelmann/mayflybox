//! Launch-readiness, supply-chain, read-only inspect, MCP, and hook pins for MF-19 through MF-21.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("failed to read {rel}: {e}"))
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "mayflybox-v040-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn find_python() -> &'static str {
    for candidate in ["python3", "python"] {
        if Command::new(candidate)
            .args(["-c", "import sys"])
            .status()
            .is_ok_and(|s| s.success())
        {
            return candidate;
        }
    }
    panic!("python3 or python interpreter not found on PATH");
}

fn json_string_literal(raw: &str) -> String {
    serde_json::to_string(raw).unwrap()
}

#[test]
fn mf19_supply_chain_workflows_homebrew_and_bench_are_pinned_and_complete() {
    let deny = read("deny.toml");
    assert!(deny.contains("yanked = \"deny\""));
    assert!(deny.contains("wildcards = \"deny\""));
    assert!(deny.contains("unknown-registry = \"deny\""));
    assert!(deny.contains("unknown-git = \"deny\""));
    assert!(deny.contains("[licenses]") && deny.contains("\"Zlib\""));

    let ignore = read(".codexignore");
    assert!(ignore.contains("target/"));
    assert!(ignore.contains(".venv/"));

    let dependabot = read(".github/dependabot.yml");
    assert!(dependabot.contains("package-ecosystem: cargo"));
    assert!(dependabot.contains("package-ecosystem: github-actions"));

    let ci = read(".github/workflows/ci.yml");
    assert!(ci.contains("cargo-deny-action@bb119f768ea239e765aeaef5769558d4f21213aa"));
    assert!(ci.contains("ai-plugin-scanner-action@73376037d699497132dc1587f82e8abcbd426369"));
    assert!(ci.contains("min_score: \"100\""));

    let portability = read(".github/workflows/portability.yml");
    assert!(portability.contains("permissions:\n  contents: read"));
    assert!(portability.contains("persist-credentials: false"));
    assert!(portability.contains("cargo-deny-action@bb119f768ea239e765aeaef5769558d4f21213aa"));

    let release = read(".github/workflows/release.yml");
    assert!(release
        .contains("actions/attest-build-provenance@4d101475d8b20a2381f78447822ac1eab6504dd8"));

    for rel in [
        ".github/workflows/ci.yml",
        ".github/workflows/portability.yml",
        ".github/workflows/docs.yml",
        ".github/workflows/release.yml",
    ] {
        let wf = read(rel);
        for line in wf.lines() {
            if let Some((_, after)) = line.split_once("uses:") {
                let uses_ref = after.split_whitespace().next().unwrap_or("");
                if uses_ref.starts_with("./") {
                    continue;
                }
                let Some((_, pin)) = uses_ref.split_once('@') else {
                    panic!("{rel} has unpinned action {uses_ref}");
                };
                assert_eq!(pin.len(), 40, "{rel} non-40-hex SHA pin {uses_ref}");
                assert!(
                    pin.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
                    "{rel} non-lowercase hex pin {pin}"
                );
            }
        }
    }

    let sh = read("install.sh");
    assert!(sh.contains("VERSION=\"v0.4.0\""));
    assert!(sh.contains("*[!0-9a-f]*"));
    assert!(sh.contains("mv -f"));

    let rb = read("packaging/homebrew/mayflybox.rb");
    assert!(rb.contains("class Mayflybox < Formula"));
    assert!(rb.contains("version \"0.4.0\""));
    assert!(rb.contains("depends_on :linux"));
    assert!(rb.contains("x86_64-unknown-linux-gnu.tar.gz"));
    assert!(rb.contains("aarch64-unknown-linux-gnu.tar.gz"));

    let bench_src = read("examples/bench.rs");
    assert!(!bench_src.contains("API_KEY") && !bench_src.contains("SECRET"));
    let bench = Command::new("cargo")
        .args(["run", "--quiet", "--example", "bench"])
        .current_dir(repo_root())
        .output()
        .unwrap();
    assert!(
        bench.status.success(),
        "bench failed: {}",
        String::from_utf8_lossy(&bench.stderr)
    );
    let out = String::from_utf8_lossy(&bench.stdout);
    assert!(
        out.contains("explain_spec (pre-prepare + ro-bind)"),
        "{out}"
    );
    assert!(out.contains("RunReport::to_json"), "{out}");
}

#[test]
fn mf20_doctor_and_explain_cli_are_readonly_and_strict() {
    let dir = temp_dir("doctor-explain");
    let absent_root = dir.join("absent-root");
    assert!(!absent_root.exists());

    let doc_out = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .args([
            "doctor",
            "--root",
            absent_root.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(doc_out.status.code(), Some(0));
    assert!(
        !absent_root.exists(),
        "doctor must never create the inspected --root directory"
    );
    let doc_json = String::from_utf8_lossy(&doc_out.stdout);
    assert!(
        doc_json.contains("\"default_backend\": \"namespace\""),
        "{doc_json}"
    );
    assert!(doc_json.contains("\"exists\": false"), "{doc_json}");

    // Seed a synthetic root carrying valid orphan, wrong provenance, oversized provenance, clean marker, and symlink.
    let inspect_dir = dir.join("inspect-root");
    std::fs::create_dir_all(inspect_dir.join("run-aaaa1111")).unwrap();
    std::fs::write(
        inspect_dir.join("run-aaaa1111/.mayfly-provenance"),
        "aaaa1111",
    )
    .unwrap();
    std::fs::create_dir_all(inspect_dir.join("run-bbbb2222")).unwrap();
    std::fs::write(
        inspect_dir.join("run-bbbb2222/.mayfly-provenance"),
        "wrong-id",
    )
    .unwrap();
    std::fs::create_dir_all(inspect_dir.join("run-cccc3333")).unwrap();
    std::fs::write(
        inspect_dir.join("run-cccc3333/.mayfly-provenance"),
        "x".repeat(300),
    )
    .unwrap();
    std::fs::write(inspect_dir.join(".mayfly-clean-dddd4444"), "deadbeef").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/passwd", inspect_dir.join("run-syml5555")).unwrap();

    let populated = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .args(["doctor", "--root", inspect_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(populated.status.code(), Some(0));
    let pop_text = String::from_utf8_lossy(&populated.stdout);
    assert!(pop_text.contains("\"valid_orphans\": 1"), "{pop_text}");
    assert!(
        pop_text.contains("\"mismatched_provenance\": 2"),
        "{pop_text}"
    );
    assert!(pop_text.contains("\"clean_markers\": 1"), "{pop_text}");
    #[cfg(unix)]
    assert!(pop_text.contains("\"symlinks\": 1"), "{pop_text}");
    assert!(
        !pop_text.contains("/etc/passwd"),
        "doctor leaked symlink target"
    );
    assert!(
        inspect_dir.join("run-aaaa1111").exists()
            && inspect_dir.join(".mayfly-clean-dddd4444").exists(),
        "doctor must never delete entries"
    );

    // Explain never discloses environment values or creates dirs on missing --root.
    let sentinel = "SYNTHETIC-TEST-VALUE-DO-NOT-LEAK";
    let bind_file = dir.join("readonly.txt");
    std::fs::write(&bind_file, "ok").unwrap();
    let exp_out = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .env("MAYFLY_DEMO_SECRET", sentinel)
        .args([
            "explain",
            "--root",
            absent_root.to_str().unwrap(),
            "--allow-env",
            "MAYFLY_DEMO_SECRET",
            "--ro-bind",
            &format!("{}:/inputs/readonly.txt", bind_file.display()),
            "--timeout",
            "10",
            "--",
            "/bin/echo",
            "hi",
        ])
        .output()
        .unwrap();
    assert_eq!(exp_out.status.code(), Some(0));
    assert!(!absent_root.exists());
    let exp_str = String::from_utf8_lossy(&exp_out.stdout);
    assert!(exp_str.contains("\"pre_prepare_ok\": true"), "{exp_str}");
    assert!(exp_str.contains("\"MAYFLY_DEMO_SECRET\""), "{exp_str}");
    assert!(
        !exp_str.contains(sentinel),
        "explain must never print env values"
    );

    // Bad flags on doctor/explain/mcp-config exit 2 cleanly.
    for bad in [
        &["doctor", "--unknown"][..],
        &["explain", "--unknown"][..],
        &["mcp-config", "unknown"][..],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
            .args(bad)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
        assert!(out.stdout.is_empty(), "{bad:?}");
    }
}

#[test]
fn mf20_mcp_server_and_config_enforce_readonly_and_strict_json() {
    let dir = temp_dir("mcp");
    let root_dir = dir.join("managed");
    std::fs::create_dir_all(&root_dir).unwrap();
    let bind_file = dir.join("input.txt");
    std::fs::write(&bind_file, "data").unwrap();
    let never_created = dir.join("never-created");

    for (client, expected_key) in [
        ("claude", "\"mcpServers\""),
        ("codex", "\"mcp_servers\""),
        ("cursor", "\"mcpServers\""),
        ("generic", "\"transport\": \"stdio\""),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
            .args(["mcp-config", "--client", client])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "client={client}");
        let s = String::from_utf8_lossy(&out.stdout);
        assert!(s.contains(expected_key), "{client} -> {s}");
        assert!(s.contains("\"mayflybox\""), "{client} -> {s}");
    }

    let root_json = json_string_literal(root_dir.to_str().unwrap());
    let bind_json = json_string_literal(&format!("{}:/inputs/input.txt", bind_file.display()));
    let never_json = json_string_literal(never_created.to_str().unwrap());
    let oversized = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\",\"pad\":\"{}\"}}",
        "a".repeat(1024 * 1024 + 64)
    );
    let requests = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#.to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"mayflybox_backends","arguments":{}}}"#.to_string(),
        format!(r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"mayflybox_doctor","arguments":{{"root":{never_json}}}}}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"mayflybox_inspect_root","arguments":{{"root":{root_json}}}}}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{{"name":"mayflybox_explain","arguments":{{"root":{never_json},"allow_env":["SECRET_NAME"],"ro_binds":[{bind_json}],"timeout_seconds":5}}}}}}"#),
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"mayflybox_doctor","arguments":{"extra":1}}}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":8,"id":8,"method":"ping"}"#.to_string(),
        oversized,
        r#"{"jsonrpc":"2.0","id":true,"method":"ping"}"#.to_string(),
    ];

    let mut child = Command::new(env!("CARGO_BIN_EXE_mayflybox"))
        .arg("mcp")
        .env("SECRET_NAME", "SYNTHETIC-TEST-VALUE-SECRET")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        for req in &requests {
            writeln!(stdin, "{req}").unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(!never_created.exists(), "MCP created dir on explain/doctor");

    let stdout_all = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout_all.contains("SYNTHETIC-TEST-VALUE-SECRET"));
    let lines: Vec<&str> = stdout_all
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect();
    // Notification at index 1 produces no output -> 10 responses.
    assert_eq!(lines.len(), 10, "{lines:#?}");
    assert!(lines[0].contains("\"serverInfo\""));
    assert!(lines[1].contains("mayflybox_doctor") && lines[1].contains("mayflybox_explain"));
    assert!(!lines[1].contains("mayflybox_run"));
    assert!(lines[2].contains("\\\"namespace\\\""));
    assert!(lines[3].contains("\\\"pre_prepare_supported\\\": true"));
    assert!(lines[4].contains("\\\"exists\\\": true"));
    assert!(lines[5].contains("\\\"pre_prepare_ok\\\": true") && lines[5].contains("SECRET_NAME"));
    assert!(lines[6].contains("-32602") && lines[6].contains("unknown argument extra"));
    assert!(lines[7].contains("-32700") && lines[7].contains("duplicate JSON key id"));
    assert!(lines[8].contains("-32700") && lines[8].contains("1 MiB bound"));
    assert!(lines[9].contains("-32600"));
}

#[test]
fn mf20_plugins_skill_and_fail_closed_pretooluse_hooks() {
    for manifest in [
        ".claude-plugin/plugin.json",
        ".codex-plugin/plugin.json",
        ".cursor-plugin/plugin.json",
    ] {
        let text = read(manifest);
        assert!(text.contains("\"0.4.0\""), "{manifest} missing 0.4.0");
        assert!(
            text.contains("\"mayflybox\""),
            "{manifest} missing mayflybox"
        );
        let ok = Command::new(find_python())
            .args(["-c", "import json, sys; json.load(open(sys.argv[1]))"])
            .arg(repo_root().join(manifest))
            .status()
            .unwrap();
        assert!(ok.success(), "{manifest} invalid JSON");
    }

    let skill = read("skills/mayflybox/SKILL.md");
    assert!(skill.contains("mayflybox_doctor") && skill.contains("mayflybox_explain"));

    let hook = repo_root().join("examples/hooks/claude-pre-tool-use.py");
    let run_hook = |payload: &str| {
        let mut child = Command::new(find_python())
            .arg(&hook)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(payload.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };

    assert_eq!(run_hook("{bad").status.code(), Some(2));
    assert_eq!(run_hook("[]").status.code(), Some(2));

    for denied in [
        r#"{"tool_name":"Write","tool_input":{"file_path":"run-1/.mayfly-provenance"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -f /tmp/runs/.mayfly-clean-abc123"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":": > run-1/.mayfly-provenance"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"mayflybox run --root /tmp/r --net -- /bin/true"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"mayflybox run --root /tmp/r --ro-bind ./a:/etc/passwd -- /bin/true"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"'mayflybox' run --root /tmp/r --ro-bind ./a:/work/../etc -- /bin/true"}}"#,
    ] {
        let out = run_hook(denied);
        assert_eq!(out.status.code(), Some(0), "{denied}");
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("\"permissionDecision\": \"deny\""),
            "{denied} -> {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    for allowed in [
        r#"{"tool_name":"Bash","tool_input":{"command":"mayflybox doctor --root /tmp/r"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"mayflybox run --root /tmp/r --ro-bind ./in:/inputs -- /bin/cat /inputs/a"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"README.md"}}"#,
    ] {
        let out = run_hook(allowed);
        assert_eq!(out.status.code(), Some(0), "{allowed}");
        assert!(out.stdout.is_empty(), "unexpected denial on {allowed}");
    }

    #[cfg(unix)]
    {
        let wrapper = repo_root().join("examples/hooks/shell-wrapper.sh");
        assert!(Command::new("sh")
            .args(["-n", wrapper.to_str().unwrap()])
            .status()
            .unwrap()
            .success());
        let bad = Command::new("sh").arg(&wrapper).output().unwrap();
        assert_eq!(bad.status.code(), Some(2));
    }
}

#[test]
fn mf21_media_assets_and_twelve_chapter_handbook() {
    let summary = read("book/src/SUMMARY.md");
    let chapters: Vec<&str> = summary
        .lines()
        .filter_map(|line| {
            let (_, after) = line.split_once("](./")?;
            let (rel, _) = after.split_once(')')?;
            Some(rel)
        })
        .collect();
    assert!(
        chapters.len() >= 12,
        "expected 12+ handbook chapters, found {chapters:?}"
    );

    for rel in [
        "docs/media/mayflybox-lockup-dark.svg",
        "docs/media/mayflybox-lockup-light.svg",
        "docs/media/how-it-works-dark.svg",
        "docs/media/how-it-works-light.svg",
        "docs/media/three-layer-teardown-dark.svg",
        "docs/media/three-layer-teardown-light.svg",
        "docs/media/safety-stack-dark.svg",
        "docs/media/safety-stack-light.svg",
        "docs/media/icon.png",
        "docs/media/social-card-dark.png",
        "docs/media/demo.gif",
        "docs/media/demo-poster.png",
        "scripts/media/render_assets.py",
    ] {
        assert!(repo_root().join(rel).is_file(), "missing asset {rel}");
    }

    let check = Command::new(find_python())
        .args(["scripts/media/render_assets.py", "--check"])
        .current_dir(repo_root())
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "render_assets.py --check failed: stdout={} stderr={}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
}
