//! The mayflybox command line.
//!
//! mayflybox run takes a root directory and a command, runs the
//! command in a fresh sandbox under that root, prints the run
//! report as json, and exits with the task exit code. A harness
//! error exits at 125 and a task killed by a signal exits at
//! 128 plus the signal number. The exit code alone does not
//! always tell the three outcomes apart, because a task can
//! itself exit at 125 or at a signal's code. The report is
//! what separates them there. Its outcome field tells a
//! harness error from a task outcome, and its task_signal
//! and task_exit_code fields tell a signal death from an
//! exit at the same code.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use crate::inspect::{
    doctor_report, doctor_report_to_value, explain_report_to_value, explain_spec,
    format_doctor_text, format_explain_text,
};
use crate::mcp::{mcp_config_json, serve_stdio};
use crate::{
    get_backend, Outcome, RunReport, RunSpec, HARNESS_EXIT_CODE, MAX_CPU_CEILING_SECONDS,
    MAX_CPU_FLOOR_SECONDS, MAX_MEMORY_FLOOR_BYTES, TIMEOUT_FLOOR_SECONDS,
};

fn write_line_checked(out: &mut dyn Write, err: &mut dyn Write, text: &str) -> i32 {
    if writeln!(out, "{text}").and_then(|_| out.flush()).is_err() {
        let _ = writeln!(err, "mayflybox could not write its output");
        return HARNESS_EXIT_CODE;
    }
    0
}

fn completions_script(shell: &str) -> Option<&'static str> {
    match shell {
        "bash" => Some(
            "_mayflybox_completions() {\n    local cur prev\n    cur=\"${COMP_WORDS[COMP_CWORD]}\"\n    prev=\"${COMP_WORDS[COMP_CWORD-1]}\"\n    if [[ ${COMP_CWORD} -eq 1 ]]; then\n        COMPREPLY=( $(compgen -W \"run doctor explain mcp mcp-config completions -h --help -V --version --root --backend --allow-env --ro-bind --net --timeout --max-cpu --max-memory --format --client\" -- \"${cur}\") )\n        return 0\n    fi\n    if [[ \"${prev}\" == \"completions\" ]]; then\n        COMPREPLY=( $(compgen -W \"bash zsh fish powershell\" -- \"${cur}\") )\n        return 0\n    fi\n    if [[ \"${prev}\" == \"--client\" || \"${prev}\" == \"mcp-config\" ]]; then\n        COMPREPLY=( $(compgen -W \"claude codex cursor generic\" -- \"${cur}\") )\n        return 0\n    fi\n    COMPREPLY=( $(compgen -W \"run doctor explain mcp mcp-config completions -h --help -V --version --root --backend --allow-env --ro-bind --net --timeout --max-cpu --max-memory --format --client\" -- \"${cur}\") )\n}\ncomplete -F _mayflybox_completions mayflybox\n",
        ),
        "zsh" => Some(
            "#compdef mayflybox\n_mayflybox() {\n    local -a subcommands\n    subcommands=('run' 'doctor' 'explain' 'mcp' 'mcp-config' 'completions')\n    if (( CURRENT == 2 )); then\n        _describe 'command' subcommands\n    elif [[ ${words[2]} == completions ]]; then\n        compadd bash zsh fish powershell\n    elif [[ ${words[2]} == mcp-config ]]; then\n        compadd claude codex cursor generic\n    else\n        _files\n    fi\n}\ncompdef _mayflybox mayflybox\n",
        ),
        "fish" => Some(
            "complete -c mayflybox -n '__fish_use_subcommand' -a 'run doctor explain mcp mcp-config completions'\ncomplete -c mayflybox -n '__fish_seen_subcommand_from completions' -a 'bash zsh fish powershell'\ncomplete -c mayflybox -n '__fish_seen_subcommand_from mcp-config' -a 'claude codex cursor generic'\n",
        ),
        "powershell" => Some(
            "Register-ArgumentCompleter -Native -CommandName mayflybox -ScriptBlock {\n    param($wordToComplete, $commandAst, $cursorPosition)\n    $items = @('run', 'doctor', 'explain', 'mcp', 'mcp-config', 'completions', '-h', '--help', '-V', '--version', '--root', '--backend', '--allow-env', '--ro-bind', '--net', '--timeout', '--max-cpu', '--max-memory', '--format', '--client', 'bash', 'zsh', 'fish', 'powershell', 'claude', 'codex', 'cursor', 'generic', 'json', 'text')\n    $items | Where-Object { $_ -like \"$wordToComplete*\" } | ForEach-Object {\n        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)\n    }\n}\n",
        ),
        _ => None,
    }
}

const COMPLETIONS_USAGE: &str = "usage: mayflybox completions {bash,zsh,fish,powershell}";
const DOCTOR_USAGE: &str = "usage: mayflybox doctor [--root DIR] [--format {json,text}]";
const EXPLAIN_USAGE: &str = "usage: mayflybox explain [--root DIR] [--backend NAME] [--allow-env KEY]... [--ro-bind HOST:SANDBOX]... [--net] [--timeout SECONDS] [--max-cpu SECONDS] [--max-memory BYTES] [--format {json,text}] [-- COMMAND...]";
const MCP_USAGE: &str = "usage: mayflybox mcp";
const MCP_CONFIG_USAGE: &str = "usage: mayflybox mcp-config --client {claude,codex,cursor,generic}";
const USAGE: &str = "usage: mayflybox run --root DIR [--backend NAME] [--allow-env KEY]... [--ro-bind HOST:SANDBOX]... [--net] [--timeout SECONDS] [--max-cpu SECONDS] [--max-memory BYTES] -- COMMAND...";

/// Read one bound option value in the refusal classes the
/// command line uses for every value it takes. A missing
/// value, a value that does not read as a whole count, and a
/// value under the bound floor each refuse at exit 2 in their
/// own words, and no report is printed for any of them, as no
/// report is printed for any malformed call. The floor unit
/// is the unit word of this bound, and the floor refusal
/// forms its words from the floor count and that unit. A
/// bound that carries a ceiling refuses a value over it in
/// the same class, in the words of its bound, and a bound
/// with no ceiling passes none. A value written in digits
/// alone that stands past the widest count the parser
/// carries is still a whole count, so the whole count
/// refusal would be false for it; it refuses in range words
/// instead, the ceiling words of its bound where the bound
/// carries a ceiling and a widest count refusal where it
/// carries none.
fn bound_value(
    subcommand: &str,
    value: Option<OsString>,
    name: &str,
    floor: u64,
    floor_unit: &str,
    ceiling: Option<u64>,
    err: &mut dyn Write,
) -> Result<u64, i32> {
    let value = string_value(subcommand, value, name, err)?;
    let ceiling_refusal = |err: &mut dyn Write, ceiling: u64| {
        let _ = writeln!(
            err,
            "{subcommand} needs {} of at most {} seconds",
            name, ceiling
        );
    };
    let text = value.to_string_lossy();
    let parsed: u64 = match text.parse() {
        Ok(parsed) => parsed,
        Err(_) => {
            if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
                // The value reads as a whole count and stands
                // past the widest count the parser carries, so
                // the whole count words would be false for it.
                // It refuses in range words instead.
                if let Some(ceiling) = ceiling {
                    ceiling_refusal(err, ceiling);
                } else {
                    let _ = writeln!(
                        err,
                        "{subcommand} needs a value after {} no larger than {}",
                        name,
                        u64::MAX
                    );
                }
                return Err(2);
            }
            let _ = writeln!(err, "{subcommand} needs a whole number after {}", name);
            return Err(2);
        }
    };
    if parsed < floor {
        let _ = writeln!(
            err,
            "{subcommand} needs {} of at least {} {}",
            name, floor, floor_unit
        );
        return Err(2);
    }
    if let Some(ceiling) = ceiling {
        if parsed > ceiling {
            ceiling_refusal(err, ceiling);
            return Err(2);
        }
    }
    Ok(parsed)
}

/// Read one valued string option in the refusal class the
/// command line uses for a missing value. The bound options
/// read through bound_value in this same shape, a helper
/// returning the value or the exit code after writing its
/// refusal; the string options read through here, and the
/// refusal is the one sentence every valued option answers
/// with where its value is missing or option shaped.
fn string_value(
    subcommand: &str,
    value: Option<OsString>,
    name: &str,
    err: &mut dyn Write,
) -> Result<OsString, i32> {
    match value {
        Some(value) => Ok(value),
        None => {
            let _ = writeln!(err, "{subcommand} needs a value after {}", name);
            Err(2)
        }
    }
}

fn parse_output_format(
    subcommand: &str,
    value: OsString,
    err: &mut dyn Write,
) -> Result<String, i32> {
    let fmt_s = value.to_string_lossy().into_owned();
    if fmt_s != "json" && fmt_s != "text" {
        let _ = writeln!(err, "{subcommand} needs --format json or text");
        return Err(2);
    }
    Ok(fmt_s)
}

fn build_run_spec(parsed: &ParsedRunOptions, command: Vec<OsString>, root: PathBuf) -> RunSpec {
    let mut allow_env = parsed.allow_env.clone();
    if allow_env.is_empty() {
        allow_env.push(OsString::from("PATH"));
    }
    let mut spec = RunSpec::new(command, root);
    spec.allow_env = allow_env;
    spec.ro_binds = parsed.ro_binds.clone();
    spec.network = parsed.network;
    spec.timeout_seconds = parsed.timeout_seconds;
    spec.max_cpu_seconds = parsed.max_cpu_seconds;
    spec.max_memory_bytes = parsed.max_memory_bytes;
    spec
}

struct ParsedRunOptions {
    root: Option<PathBuf>,
    backend: String,
    allow_env: Vec<OsString>,
    ro_binds: Vec<(PathBuf, PathBuf)>,
    network: bool,
    timeout_seconds: Option<u64>,
    max_cpu_seconds: Option<u64>,
    max_memory_bytes: Option<u64>,
    format: String,
    command: Vec<OsString>,
}

fn option_value(rest: &[OsString], index: usize) -> Option<OsString> {
    rest.get(index + 1).and_then(|value| {
        if value.to_string_lossy().starts_with('-') {
            None
        } else {
            Some(value.clone())
        }
    })
}

fn parse_run_options(
    subcommand: &str,
    usage: &str,
    rest: &[OsString],
    allow_format: bool,
    err: &mut dyn Write,
) -> Result<ParsedRunOptions, i32> {
    let mut root: Option<PathBuf> = None;
    let mut backend = "namespace".to_string();
    let mut allow_env: Vec<OsString> = Vec::new();
    let mut ro_binds: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut normalized_destinations: Vec<PathBuf> = Vec::new();
    let mut network = false;
    let mut timeout_seconds: Option<u64> = None;
    let mut max_cpu_seconds: Option<u64> = None;
    let mut max_memory_bytes: Option<u64> = None;
    let mut format = "json".to_string();
    let mut command: Vec<OsString> = Vec::new();
    let mut index = 0;

    while index < rest.len() {
        let arg = &rest[index];
        let text = arg.to_string_lossy().into_owned();
        if text == "--" {
            command = rest[index + 1..].to_vec();
            break;
        }
        match text.as_str() {
            "--root" => {
                let value = string_value(subcommand, option_value(rest, index), "--root", err)?;
                root = Some(PathBuf::from(value));
                index += 2;
            }
            "--backend" => {
                let value = string_value(subcommand, option_value(rest, index), "--backend", err)?;
                backend = value.to_string_lossy().into_owned();
                index += 2;
            }
            "--allow-env" => {
                let value =
                    string_value(subcommand, option_value(rest, index), "--allow-env", err)?;
                allow_env.push(value);
                index += 2;
            }
            "--ro-bind" => {
                let raw = string_value(subcommand, option_value(rest, index), "--ro-bind", err)?;
                let bytes = raw.as_os_str().as_bytes();
                let Some(colon) = bytes.iter().position(|&b| b == b':') else {
                    let _ = writeln!(err, "{subcommand} needs --ro-bind in HOST:SANDBOX form");
                    return Err(2);
                };
                let host_bytes = &bytes[..colon];
                let sandbox_bytes = &bytes[colon + 1..];
                if host_bytes.is_empty() || sandbox_bytes.is_empty() {
                    let _ = writeln!(err, "{subcommand} needs --ro-bind in HOST:SANDBOX form");
                    return Err(2);
                }
                let pair = (
                    PathBuf::from(OsStr::from_bytes(host_bytes)),
                    PathBuf::from(OsStr::from_bytes(sandbox_bytes)),
                );
                match crate::namespace::validate_ro_bind_destination(
                    &pair,
                    &normalized_destinations,
                ) {
                    Ok(norm_dst) => {
                        normalized_destinations.push(norm_dst);
                        ro_binds.push(pair);
                    }
                    Err(detail) => {
                        let _ = writeln!(err, "{subcommand} refused --ro-bind, {}", detail);
                        return Err(2);
                    }
                }
                index += 2;
            }
            "--net" => {
                network = true;
                index += 1;
            }
            "--timeout" => {
                let value = bound_value(
                    subcommand,
                    option_value(rest, index),
                    "--timeout",
                    TIMEOUT_FLOOR_SECONDS,
                    "second",
                    None,
                    err,
                )?;
                timeout_seconds = Some(value);
                index += 2;
            }
            "--max-cpu" => {
                let value = bound_value(
                    subcommand,
                    option_value(rest, index),
                    "--max-cpu",
                    MAX_CPU_FLOOR_SECONDS,
                    "second",
                    Some(MAX_CPU_CEILING_SECONDS),
                    err,
                )?;
                max_cpu_seconds = Some(value);
                index += 2;
            }
            "--max-memory" => {
                let value = bound_value(
                    subcommand,
                    option_value(rest, index),
                    "--max-memory",
                    MAX_MEMORY_FLOOR_BYTES,
                    "bytes",
                    None,
                    err,
                )?;
                max_memory_bytes = Some(value);
                index += 2;
            }
            "--format" if allow_format => {
                let value = string_value(subcommand, option_value(rest, index), "--format", err)?;
                format = parse_output_format(subcommand, value, err)?;
                index += 2;
            }
            _ => {
                if text.starts_with('-') && text.len() > 1 {
                    let _ = writeln!(err, "{subcommand} does not know the option {}", text);
                    let _ = writeln!(err, "{}", usage);
                    return Err(2);
                }
                command = rest[index..].to_vec();
                break;
            }
        }
    }
    if !command.is_empty() && command[0].as_os_str() == "--" {
        command.remove(0);
    }
    Ok(ParsedRunOptions {
        root,
        backend,
        allow_env,
        ro_binds,
        network,
        timeout_seconds,
        max_cpu_seconds,
        max_memory_bytes,
        format,
        command,
    })
}

fn handle_doctor(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.len() == 1 && (args[0] == "-h" || args[0] == "--help") {
        return write_line_checked(out, err, DOCTOR_USAGE);
    }
    let mut root: Option<PathBuf> = None;
    let mut format = "json".to_string();
    let mut idx = 0;
    while idx < args.len() {
        let tok = args[idx].to_string_lossy();
        match tok.as_ref() {
            "--root" => {
                match string_value("mayflybox doctor", option_value(args, idx), "--root", err) {
                    Ok(v) => {
                        root = Some(PathBuf::from(v));
                        idx += 2;
                    }
                    Err(code) => return code,
                }
            }
            "--format" => {
                match string_value("mayflybox doctor", option_value(args, idx), "--format", err) {
                    Ok(v) => match parse_output_format("mayflybox doctor", v, err) {
                        Ok(s) => {
                            format = s;
                            idx += 2;
                        }
                        Err(code) => return code,
                    },
                    Err(code) => return code,
                }
            }
            other => {
                let _ = writeln!(err, "mayflybox doctor does not know the argument {other}");
                let _ = writeln!(err, "{DOCTOR_USAGE}");
                return 2;
            }
        }
    }
    let report = doctor_report(root.as_deref());
    let rendered = if format == "text" {
        format_doctor_text(&report)
    } else {
        serde_json::to_string_pretty(&doctor_report_to_value(&report))
            .unwrap_or_else(|_| "{}".to_string())
    };
    write_line_checked(out, err, &rendered)
}

fn handle_explain(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.len() == 1 && (args[0] == "-h" || args[0] == "--help") {
        return write_line_checked(out, err, EXPLAIN_USAGE);
    }
    let parsed = match parse_run_options("mayflybox explain", EXPLAIN_USAGE, args, true, err) {
        Ok(opts) => opts,
        Err(code) => return code,
    };
    let root = parsed
        .root
        .clone()
        .unwrap_or_else(|| PathBuf::from("/tmp/mayfly-runs"));
    let cmd = if parsed.command.is_empty() {
        vec![OsString::from("/bin/true")]
    } else {
        parsed.command.clone()
    };
    let spec = build_run_spec(&parsed, cmd, root);
    let rep = explain_spec(&parsed.backend, &spec);
    let rendered = if parsed.format == "text" {
        format_explain_text(&rep)
    } else {
        serde_json::to_string_pretty(&explain_report_to_value(&rep))
            .unwrap_or_else(|_| "{}".to_string())
    };
    write_line_checked(out, err, &rendered)
}

fn handle_mcp(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.len() == 1 && (args[0] == "-h" || args[0] == "--help") {
        return write_line_checked(out, err, MCP_USAGE);
    }
    if !args.is_empty() {
        let _ = writeln!(err, "{MCP_USAGE}");
        return 2;
    }
    let stdin = std::io::stdin();
    let mut locked = stdin.lock();
    if serve_stdio(&mut locked, out).is_err() {
        let _ = writeln!(err, "mayflybox could not write its output");
        return HARNESS_EXIT_CODE;
    }
    0
}

fn handle_mcp_config(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.len() == 1 && (args[0] == "-h" || args[0] == "--help") {
        return write_line_checked(out, err, MCP_CONFIG_USAGE);
    }
    let client = if args.len() == 2 && args[0] == "--client" {
        args[1].to_string_lossy().into_owned()
    } else if args.len() == 1 && !args[0].to_string_lossy().starts_with('-') {
        args[0].to_string_lossy().into_owned()
    } else {
        let _ = writeln!(err, "{MCP_CONFIG_USAGE}");
        return 2;
    };
    match mcp_config_json(&client) {
        Ok(json) => write_line_checked(out, err, &json),
        Err(msg) => {
            let _ = writeln!(err, "{msg}");
            2
        }
    }
}

/// The command line entry point. The argument list excludes the
/// program name. Output goes to the two writers, and the return
/// value is the process exit code.
pub fn cli_main(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.len() == 1 {
        let sole = args[0].as_os_str();
        if sole == "-h" || sole == "--help" {
            return write_line_checked(out, err, USAGE);
        }
        if sole == "-V" || sole == "--version" {
            return write_line_checked(
                out,
                err,
                &format!("mayflybox {}", env!("CARGO_PKG_VERSION")),
            );
        }
    }
    if let Some(sub) = args.first().map(|a| a.to_string_lossy()) {
        match sub.as_ref() {
            "doctor" => return handle_doctor(&args[1..], out, err),
            "explain" => return handle_explain(&args[1..], out, err),
            "mcp" => return handle_mcp(&args[1..], out, err),
            "mcp-config" => return handle_mcp_config(&args[1..], out, err),
            "completions" => {
                return match args.get(1).map(|a| a.to_string_lossy()) {
                    Some(flag) if args.len() == 2 && (flag == "-h" || flag == "--help") => {
                        write_line_checked(out, err, COMPLETIONS_USAGE)
                    }
                    Some(shell) if args.len() == 2 => match completions_script(&shell) {
                        Some(script) => {
                            if out
                                .write_all(script.as_bytes())
                                .and_then(|_| out.flush())
                                .is_err()
                            {
                                let _ = writeln!(err, "mayflybox could not write its output");
                                return HARNESS_EXIT_CODE;
                            }
                            0
                        }
                        None => {
                            let _ = writeln!(
                                err,
                                "mayflybox completions needs bash, zsh, fish, or powershell"
                            );
                            2
                        }
                    },
                    _ => {
                        let _ = writeln!(err, "{}", COMPLETIONS_USAGE);
                        2
                    }
                };
            }
            _ => {}
        }
    }
    if args.is_empty() || args[0].as_os_str() != "run" {
        let _ = writeln!(err, "{}", USAGE);
        return 2;
    }
    let parsed = match parse_run_options("mayflybox run", USAGE, &args[1..], false, err) {
        Ok(opts) => opts,
        Err(code) => return code,
    };
    let command = parsed.command.clone();
    if command.is_empty() {
        let _ = writeln!(err, "mayflybox run needs a command after --");
        return 2;
    }
    let root = match parsed.root.clone() {
        Some(root) => root,
        None => {
            let _ = writeln!(err, "mayflybox run needs a --root directory");
            let _ = writeln!(err, "{}", USAGE);
            return 2;
        }
    };
    let spec = build_run_spec(&parsed, command.clone(), root);
    let backend = parsed.backend;
    let report = match get_backend(&backend) {
        Ok(backend_impl) => backend_impl.run(&spec),
        Err(exc) => RunReport::early_refusal(&backend, command.clone(), exc.0),
    };
    // The report is the run's one product and the exit code
    // below mirrors it, so a report that could not be written
    // was never delivered and the mirror has nothing to stand
    // on. The run answers as a harness error, the code that
    // already names every other harness failure.
    if writeln!(out, "{}", report.to_json()).is_err() {
        return HARNESS_EXIT_CODE;
    }
    if report.outcome == Outcome::HarnessError {
        return HARNESS_EXIT_CODE;
    }
    if let Some(signal) = report.task_signal {
        return 128 + signal;
    }
    if let Some(code) = report.task_exit_code {
        return code;
    }
    HARNESS_EXIT_CODE
}
