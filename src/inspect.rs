//! Cross-platform read-only inspection for host readiness, run specs, and sandbox roots.

use std::io::Read;
use std::path::Path;

use crate::backend::{backend_names, get_backend};
use crate::namespace::{bound_breach, prepare_ro_binds};
use crate::provenance::{canonical_root, CLEAN_MARKER_PREFIX, PROVENANCE_NAME, RUN_DIR_PREFIX};
use crate::report::RunSpec;

const MAX_PROVENANCE_BYTES: usize = 256;

/// One inspected filesystem entry directly beneath a managed run root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootEntryInspection {
    /// Directory entry name under the root.
    pub name: String,
    /// File-type classification (`run_dir`, `clean_marker`, `symlink`, `non_regular`, `other_dir`, or `other_file`).
    pub kind: String,
    /// Diagnostic disposition (`valid_orphan`, `mismatched_provenance`, `unreadable_or_oversized_provenance`, `clean_marker`, `symlink_ignored`, `non_regular_ignored`, or `other`).
    pub status: String,
    /// Parsed `run_id` suffix when the entry follows `run-<id>` or `.mayfly-clean-<id>` naming.
    pub run_id: Option<String>,
    /// Whether `.mayfly-provenance` matched `run_id` within strict bounded regular-file limits.
    pub provenance_match: Option<bool>,
}

/// Summary produced by a strictly non-mutating scan of one managed root directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootInspection {
    /// Canonicalized spelling of the inspected root.
    pub root: String,
    /// Whether the inspected root exists as a real non-symlink directory.
    pub exists: bool,
    /// Diagnostic error message if the root itself is a symlink, non-directory, or unreadable.
    pub error: Option<String>,
    /// Total directory entries seen under the root.
    pub entries_total: usize,
    /// Number of `run-<id>` directories carrying a matching bounded provenance file.
    pub valid_orphans: usize,
    /// Number of `run-<id>` directories whose provenance was absent, non-regular, mismatched, or oversized.
    pub mismatched_provenance: usize,
    /// Number of symbolic links observed and skipped without following.
    pub symlinks: usize,
    /// Number of `.mayfly-clean-*` regular marker files observed.
    pub clean_markers: usize,
    /// Number of special files (FIFO, socket, device) ignored.
    pub non_regular: usize,
    /// Detailed per-entry findings sorted by name.
    pub entries: Vec<RootEntryInspection>,
}

/// Host readiness diagnostics gathered without mutating filesystems or spawning children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    /// Host operating system (`std::env::consts::OS`).
    pub os: String,
    /// Host CPU architecture (`std::env::consts::ARCH`).
    pub arch: String,
    /// Whether this host supports live Linux namespace sandbox execution (`linux` on `x86_64` or `aarch64`).
    pub sandbox_supported: bool,
    /// Whether cross-platform pre-prepare validation (`RunSpec` bounds, binds, `doctor`, `explain`, `mcp`) works here.
    pub pre_prepare_supported: bool,
    /// Detected path to `unshare` on Linux when present in `PATH`.
    pub unshare_path: Option<String>,
    /// Whether `/proc/self/ns/user` exists on Linux hosts (`None` on non-Linux hosts).
    pub user_ns_proc_readable: Option<bool>,
    /// Default registered backend name (`namespace`).
    pub default_backend: String,
    /// All registered backend names.
    pub backends: Vec<String>,
    /// Optional non-mutating inspection of `--root`.
    pub root_inspection: Option<RootInspection>,
}

/// Deterministic pre-prepare explanation of a candidate sandbox run specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplainReport {
    /// Requested backend name.
    pub backend: String,
    /// Whether all pre-prepare checks passed (`pre_prepare_ok`) and the host supports live Linux namespace execution.
    pub allow_run: bool,
    /// Whether pre-prepare validation (`backend`, bounds, and `--ro-bind` destination/source rules) succeeded.
    pub pre_prepare_ok: bool,
    /// Whether the current host supports live Linux namespace sandbox execution.
    pub sandbox_supported_on_host: bool,
    /// Pre-prepare refusal messages, if any.
    pub errors: Vec<String>,
    /// Network profile (`loopback-only-down` by default, or `host` when `--net` is set).
    pub network_profile: String,
    /// Allowlisted environment variable names only (secret values are never included).
    pub allow_env_keys: Vec<String>,
    /// Configured wall-clock timeout ceiling in seconds, if set.
    pub timeout_seconds: Option<u64>,
    /// Configured CPU ceiling in seconds, if set.
    pub max_cpu_seconds: Option<u64>,
    /// Configured address-space ceiling in bytes, if set.
    pub max_memory_bytes: Option<u64>,
    /// Resolved host source and normalized sandbox destination pairs from validated `--ro-bind` rules.
    pub validated_ro_binds: Vec<(String, String)>,
    /// Number of command arguments supplied.
    pub command_count: usize,
    /// Canonicalized root directory path that a run would use.
    pub root: String,
}

/// Whether the current build target supports live `mayflybox run` Linux namespace isolation.
pub fn host_supports_namespace_sandbox() -> bool {
    cfg!(target_os = "linux") && matches!(std::env::consts::ARCH, "x86_64" | "aarch64")
}

fn read_bounded_regular_provenance(path: &Path) -> Result<String, &'static str> {
    let sym = std::fs::symlink_metadata(path).map_err(|_| "missing")?;
    if sym.file_type().is_symlink() {
        return Err("symlink");
    }
    if !sym.is_file() {
        return Err("non_regular");
    }
    if sym.len() > MAX_PROVENANCE_BYTES as u64 {
        return Err("oversized");
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    let file = opts.open(path).map_err(|_| "unreadable")?;
    let meta = file.metadata().map_err(|_| "unreadable")?;
    if !meta.is_file() {
        return Err("non_regular");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if sym.dev() != meta.dev() || sym.ino() != meta.ino() {
            return Err("changed_during_open");
        }
    }
    let mut buf = Vec::with_capacity(sym.len() as usize);
    file.take((MAX_PROVENANCE_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| "unreadable")?;
    if buf.len() > MAX_PROVENANCE_BYTES {
        return Err("oversized");
    }
    let text = std::str::from_utf8(&buf).map_err(|_| "non_utf8")?;
    Ok(text.trim().to_string())
}

fn strip_trailing_separators(root: &Path) -> std::path::PathBuf {
    let raw = root.to_string_lossy();
    let trimmed = raw.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() && !raw.is_empty() {
        std::path::PathBuf::from("/")
    } else if trimmed.is_empty() {
        root.to_path_buf()
    } else {
        std::path::PathBuf::from(trimmed)
    }
}

/// Strictly inspect one run root directory without modifying files, creating directories, or following symlinks.
pub fn inspect_root(root: &Path) -> RootInspection {
    let leaf = strip_trailing_separators(root);
    match std::fs::symlink_metadata(&leaf) {
        Ok(leaf_sym) => {
            if leaf_sym.file_type().is_symlink() {
                return RootInspection {
                    root: leaf.to_string_lossy().into_owned(),
                    exists: false,
                    error: Some("root path is a symbolic link and is not followed".to_string()),
                    entries_total: 0,
                    valid_orphans: 0,
                    mismatched_provenance: 0,
                    symlinks: 1,
                    clean_markers: 0,
                    non_regular: 0,
                    entries: Vec::new(),
                };
            }
            if !leaf_sym.is_dir() {
                return RootInspection {
                    root: leaf.to_string_lossy().into_owned(),
                    exists: false,
                    error: Some("root path is not a directory".to_string()),
                    entries_total: 0,
                    valid_orphans: 0,
                    mismatched_provenance: 0,
                    symlinks: 0,
                    clean_markers: 0,
                    non_regular: 1,
                    entries: Vec::new(),
                };
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return RootInspection {
                root: leaf.to_string_lossy().into_owned(),
                exists: false,
                error: Some(format!("root cannot be inspected: {err}")),
                entries_total: 0,
                valid_orphans: 0,
                mismatched_provenance: 0,
                symlinks: 0,
                clean_markers: 0,
                non_regular: 0,
                entries: Vec::new(),
            };
        }
    }

    let canon = canonical_root(root);
    let canon_str = canon.to_string_lossy().into_owned();
    let sym = match std::fs::symlink_metadata(&canon) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return RootInspection {
                root: canon_str,
                exists: false,
                error: None,
                entries_total: 0,
                valid_orphans: 0,
                mismatched_provenance: 0,
                symlinks: 0,
                clean_markers: 0,
                non_regular: 0,
                entries: Vec::new(),
            };
        }
        Err(err) => {
            return RootInspection {
                root: canon_str,
                exists: false,
                error: Some(format!("root cannot be inspected: {err}")),
                entries_total: 0,
                valid_orphans: 0,
                mismatched_provenance: 0,
                symlinks: 0,
                clean_markers: 0,
                non_regular: 0,
                entries: Vec::new(),
            };
        }
    };

    if sym.file_type().is_symlink() {
        return RootInspection {
            root: canon_str,
            exists: false,
            error: Some("root path is a symbolic link and is not followed".to_string()),
            entries_total: 0,
            valid_orphans: 0,
            mismatched_provenance: 0,
            symlinks: 1,
            clean_markers: 0,
            non_regular: 0,
            entries: Vec::new(),
        };
    }

    if !sym.is_dir() {
        return RootInspection {
            root: canon_str,
            exists: false,
            error: Some("root path is not a directory".to_string()),
            entries_total: 0,
            valid_orphans: 0,
            mismatched_provenance: 0,
            symlinks: 0,
            clean_markers: 0,
            non_regular: 1,
            entries: Vec::new(),
        };
    }

    let rd = match std::fs::read_dir(&canon) {
        Ok(rd) => rd,
        Err(err) => {
            return RootInspection {
                root: canon_str,
                exists: true,
                error: Some(format!("root directory cannot be listed: {err}")),
                entries_total: 0,
                valid_orphans: 0,
                mismatched_provenance: 0,
                symlinks: 0,
                clean_markers: 0,
                non_regular: 0,
                entries: Vec::new(),
            };
        }
    };

    let mut report = RootInspection {
        root: canon_str,
        exists: true,
        error: None,
        entries_total: 0,
        valid_orphans: 0,
        mismatched_provenance: 0,
        symlinks: 0,
        clean_markers: 0,
        non_regular: 0,
        entries: Vec::new(),
    };

    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        report.entries_total += 1;
        let name = match entry.file_name().into_string() {
            Ok(s) => s,
            Err(os) => {
                report.non_regular += 1;
                report.entries.push(RootEntryInspection {
                    name: os.to_string_lossy().into_owned(),
                    kind: "non_utf8".to_string(),
                    status: "non_utf8_ignored".to_string(),
                    run_id: None,
                    provenance_match: None,
                });
                continue;
            }
        };
        let ftype = meta.file_type();
        if ftype.is_symlink() {
            report.symlinks += 1;
            report.entries.push(RootEntryInspection {
                name,
                kind: "symlink".to_string(),
                status: "symlink_ignored".to_string(),
                run_id: None,
                provenance_match: None,
            });
            continue;
        }
        if ftype.is_dir() {
            if let Some(run_id_str) = name.strip_prefix(RUN_DIR_PREFIX) {
                let run_id_owned = run_id_str.to_string();
                let prov_path = path.join(PROVENANCE_NAME);
                match read_bounded_regular_provenance(&prov_path) {
                    Ok(prov_id) if prov_id == run_id_owned => {
                        report.valid_orphans += 1;
                        report.entries.push(RootEntryInspection {
                            name,
                            kind: "run_dir".to_string(),
                            status: "valid_orphan".to_string(),
                            run_id: Some(run_id_owned),
                            provenance_match: Some(true),
                        });
                    }
                    Ok(_) => {
                        report.mismatched_provenance += 1;
                        report.entries.push(RootEntryInspection {
                            name,
                            kind: "run_dir".to_string(),
                            status: "mismatched_provenance".to_string(),
                            run_id: Some(run_id_owned),
                            provenance_match: Some(false),
                        });
                    }
                    Err(_) => {
                        report.mismatched_provenance += 1;
                        report.entries.push(RootEntryInspection {
                            name,
                            kind: "run_dir".to_string(),
                            status: "unreadable_or_oversized_provenance".to_string(),
                            run_id: Some(run_id_owned),
                            provenance_match: Some(false),
                        });
                    }
                }
            } else {
                report.entries.push(RootEntryInspection {
                    name,
                    kind: "other_dir".to_string(),
                    status: "other".to_string(),
                    run_id: None,
                    provenance_match: None,
                });
            }
            continue;
        }
        if ftype.is_file() {
            if let Some(run_id_str) = name.strip_prefix(CLEAN_MARKER_PREFIX) {
                let run_id_owned = run_id_str.to_string();
                report.clean_markers += 1;
                report.entries.push(RootEntryInspection {
                    name,
                    kind: "clean_marker".to_string(),
                    status: "clean_marker".to_string(),
                    run_id: Some(run_id_owned),
                    provenance_match: None,
                });
            } else {
                report.entries.push(RootEntryInspection {
                    name,
                    kind: "other_file".to_string(),
                    status: "other".to_string(),
                    run_id: None,
                    provenance_match: None,
                });
            }
            continue;
        }
        report.non_regular += 1;
        report.entries.push(RootEntryInspection {
            name,
            kind: "non_regular".to_string(),
            status: "non_regular_ignored".to_string(),
            run_id: None,
            provenance_match: None,
        });
    }

    report.entries.sort_by(|a, b| a.name.cmp(&b.name));
    report
}

fn find_unshare_path() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join("unshare");
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

/// Produce host capability diagnostics and optional read-only root inspection without side effects.
pub fn doctor_report(root: Option<&Path>) -> DoctorReport {
    let user_ns_proc_readable = if cfg!(target_os = "linux") {
        Some(Path::new("/proc/self/ns/user").exists())
    } else {
        None
    };
    DoctorReport {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        sandbox_supported: host_supports_namespace_sandbox(),
        pre_prepare_supported: true,
        unshare_path: find_unshare_path(),
        user_ns_proc_readable,
        default_backend: "namespace".to_string(),
        backends: backend_names().into_iter().map(str::to_string).collect(),
        root_inspection: root.map(inspect_root),
    }
}

/// Validate and explain a candidate `RunSpec` without creating any directory or spawning children.
pub fn explain_spec(backend: &str, spec: &RunSpec) -> ExplainReport {
    let mut errors = Vec::new();
    if let Err(err) = get_backend(backend) {
        errors.push(err.0);
    }
    if let Some(err) = bound_breach(spec) {
        errors.push(err);
    }
    let validated_ro_binds = match prepare_ro_binds(&spec.ro_binds) {
        Ok(pairs) => pairs
            .into_iter()
            .map(|(src, dst)| {
                (
                    src.to_string_lossy().into_owned(),
                    dst.to_string_lossy().into_owned(),
                )
            })
            .collect(),
        Err(err) => {
            errors.push(err);
            Vec::new()
        }
    };
    let pre_prepare_ok = errors.is_empty();
    let sandbox_supported_on_host = host_supports_namespace_sandbox();
    let allow_env_keys = spec
        .allow_env
        .iter()
        .map(|k| k.to_string_lossy().into_owned())
        .collect();

    ExplainReport {
        backend: backend.to_string(),
        allow_run: pre_prepare_ok && sandbox_supported_on_host,
        pre_prepare_ok,
        sandbox_supported_on_host,
        errors,
        network_profile: if spec.network {
            "host".to_string()
        } else {
            "loopback-only-down".to_string()
        },
        allow_env_keys,
        timeout_seconds: spec.timeout_seconds,
        max_cpu_seconds: spec.max_cpu_seconds,
        max_memory_bytes: spec.max_memory_bytes,
        validated_ro_binds,
        command_count: spec.command.len(),
        root: canonical_root(&spec.root).to_string_lossy().into_owned(),
    }
}

/// Serialize a [`RootInspection`] to `serde_json::Value`.
pub fn root_inspection_to_value(rep: &RootInspection) -> serde_json::Value {
    let entries: Vec<serde_json::Value> = rep
        .entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "name": e.name,
                "kind": e.kind,
                "status": e.status,
                "run_id": e.run_id,
                "provenance_match": e.provenance_match,
            })
        })
        .collect();
    serde_json::json!({
        "root": rep.root,
        "exists": rep.exists,
        "error": rep.error,
        "entries_total": rep.entries_total,
        "valid_orphans": rep.valid_orphans,
        "mismatched_provenance": rep.mismatched_provenance,
        "symlinks": rep.symlinks,
        "clean_markers": rep.clean_markers,
        "non_regular": rep.non_regular,
        "entries": entries,
    })
}

/// Serialize a [`DoctorReport`] to `serde_json::Value`.
pub fn doctor_report_to_value(rep: &DoctorReport) -> serde_json::Value {
    serde_json::json!({
        "os": rep.os,
        "arch": rep.arch,
        "sandbox_supported": rep.sandbox_supported,
        "pre_prepare_supported": rep.pre_prepare_supported,
        "unshare_path": rep.unshare_path,
        "user_ns_proc_readable": rep.user_ns_proc_readable,
        "default_backend": rep.default_backend,
        "backends": rep.backends,
        "root_inspection": rep.root_inspection.as_ref().map(root_inspection_to_value),
    })
}

/// Format a [`DoctorReport`] as human-readable text without side effects.
pub fn format_doctor_text(rep: &DoctorReport) -> String {
    let mut lines = vec![
        format!("os {}", rep.os),
        format!("arch {}", rep.arch),
        format!("sandbox_supported {}", rep.sandbox_supported),
        format!("pre_prepare_supported {}", rep.pre_prepare_supported),
        format!("default_backend {}", rep.default_backend),
        format!(
            "unshare_path {}",
            rep.unshare_path.as_deref().unwrap_or("none")
        ),
    ];
    if let Some(ns) = rep.user_ns_proc_readable {
        lines.push(format!("user_ns_proc_readable {ns}"));
    }
    if let Some(root) = &rep.root_inspection {
        lines.push(format!(
            "root {} exists={} valid_orphans={} mismatched={} symlinks={} clean_markers={} non_regular={}",
            root.root,
            root.exists,
            root.valid_orphans,
            root.mismatched_provenance,
            root.symlinks,
            root.clean_markers,
            root.non_regular
        ));
        if let Some(err) = &root.error {
            lines.push(format!("root_error {err}"));
        }
    }
    lines.join("\n")
}

/// Serialize an [`ExplainReport`] to `serde_json::Value`.
pub fn explain_report_to_value(rep: &ExplainReport) -> serde_json::Value {
    let binds: Vec<serde_json::Value> = rep
        .validated_ro_binds
        .iter()
        .map(|(src, dst)| serde_json::json!({"source": src, "destination": dst}))
        .collect();
    serde_json::json!({
        "backend": rep.backend,
        "allow_run": rep.allow_run,
        "pre_prepare_ok": rep.pre_prepare_ok,
        "sandbox_supported_on_host": rep.sandbox_supported_on_host,
        "errors": rep.errors,
        "network_profile": rep.network_profile,
        "allow_env_keys": rep.allow_env_keys,
        "timeout_seconds": rep.timeout_seconds,
        "max_cpu_seconds": rep.max_cpu_seconds,
        "max_memory_bytes": rep.max_memory_bytes,
        "validated_ro_binds": binds,
        "command_count": rep.command_count,
        "root": rep.root,
    })
}

/// Format an [`ExplainReport`] as human-readable text without exposing secret values.
pub fn format_explain_text(rep: &ExplainReport) -> String {
    let mut lines = vec![
        format!("backend {}", rep.backend),
        format!("allow_run {}", rep.allow_run),
        format!("pre_prepare_ok {}", rep.pre_prepare_ok),
        format!(
            "sandbox_supported_on_host {}",
            rep.sandbox_supported_on_host
        ),
        format!("network_profile {}", rep.network_profile),
        format!("allow_env_keys {}", rep.allow_env_keys.join(",")),
        format!("validated_ro_binds {}", rep.validated_ro_binds.len()),
        format!("root {}", rep.root),
    ];
    for err in &rep.errors {
        lines.push(format!("error {err}"));
    }
    lines.join("\n")
}
