//! Synthetic release microbenchmarks for mayflybox validation, root inspection, orphan sweep, and JSON serialization.

use std::ffi::OsString;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mayflybox::inspect::{explain_spec, inspect_root};
use mayflybox::provenance::{sweep_orphans_in, write_provenance, PROVENANCE_NAME};
use mayflybox::report::{Outcome, Phase, RunReport, RunSpec};

fn temp_bench_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "mayflybox-bench-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn bench<F: FnMut()>(name: &str, iters: u32, mut f: F) {
    for _ in 0..10 {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed: Duration = start.elapsed();
    let per_op_us = (elapsed.as_secs_f64() * 1_000_000.0) / f64::from(iters);
    let ops_per_sec = f64::from(iters) / elapsed.as_secs_f64();
    println!("{name:<42} {iters:>6} iters  {per_op_us:>8.2} us/op  {ops_per_sec:>10.0} ops/s");
}

fn build_sample_report() -> RunReport {
    let mut rep = RunReport::new(
        "namespace",
        "51a2b1241885",
        "/tmp/mayfly-runs/run-51a2b1241885",
        vec![OsString::from("/bin/echo"), OsString::from("hello")],
        Outcome::Task,
    );
    rep.task_exit_code = Some(0);
    rep.proc_mounted = Some(false);
    rep.sandbox_removed = Some(true);
    rep.timings_ms.set(Phase::Prepare, Some(3.715));
    rep.timings_ms.set(Phase::Start, Some(70.995));
    rep.timings_ms.set(Phase::Task, Some(0.839));
    rep.timings_ms.set(Phase::Teardown, Some(18.499));
    rep.timings_ms.set(Phase::Total, Some(104.36));
    rep.stdout_tail = "hello from the sandbox\n".to_string();
    rep
}

fn setup_synthetic_root(base: &Path, num_entries: usize) -> PathBuf {
    let root = base.join("root");
    fs::create_dir_all(&root).unwrap();
    for i in 0..num_entries {
        let run_id = format!("bench{i:06}");
        let run_dir = root.join(format!("run-{run_id}"));
        fs::create_dir_all(&run_dir).unwrap();
        if i % 2 == 0 {
            write_provenance(&run_dir, &run_id).unwrap();
        } else {
            fs::write(run_dir.join(PROVENANCE_NAME), "wrong-id").unwrap();
        }
        fs::write(root.join(format!(".mayfly-clean-{run_id}")), "deadbeef").unwrap();
    }
    root
}

fn main() {
    let bench_dir = temp_bench_dir("suite");
    let bind_file = bench_dir.join("input.txt");
    fs::write(&bind_file, "synthetic benchmark payload\n").unwrap();
    let empty_root = bench_dir.join("empty-root");
    fs::create_dir_all(&empty_root).unwrap();
    let inspected_root = setup_synthetic_root(&bench_dir, 40);
    let mock_proc = bench_dir.join("proc");
    fs::create_dir_all(mock_proc.join("99999")).unwrap();
    fs::write(mock_proc.join("99999/cmdline"), b"/bin/true\0").unwrap();

    let mut spec = RunSpec::new(
        vec![OsString::from("/bin/echo"), OsString::from("ok")],
        empty_root.clone(),
    );
    spec.timeout_seconds = Some(5);
    spec.max_cpu_seconds = Some(2);
    spec.max_memory_bytes = Some(64 * 1024 * 1024);
    spec.ro_binds = vec![(bind_file, PathBuf::from("/inputs/input.txt"))];

    let sample_report = build_sample_report();

    println!("mayflybox synthetic release benchmark");
    bench("explain_spec (pre-prepare + ro-bind)", 5000, || {
        let rep = explain_spec(black_box("namespace"), black_box(&spec));
        black_box(rep);
    });
    bench("inspect_root (empty dir)", 5000, || {
        let rep = inspect_root(black_box(&empty_root));
        black_box(rep);
    });
    bench("inspect_root (40 runs + 40 markers)", 500, || {
        let rep = inspect_root(black_box(&inspected_root));
        black_box(rep);
    });
    bench("sweep_orphans_in (all inside grace)", 1000, || {
        sweep_orphans_in(black_box(&inspected_root), black_box(&mock_proc));
    });
    bench("RunReport::to_json", 5000, || {
        let json = sample_report.to_json();
        black_box(json);
    });

    #[cfg(target_os = "linux")]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(bin) = exe
                .parent()
                .and_then(|p| p.parent())
                .map(|d| d.join("mayflybox"))
            {
                if bin.is_file() {
                    mayflybox::set_helper_exe(&bin);
                }
            }
        }
        let probe_root = bench_dir.join("ns-root");
        let _ = fs::create_dir_all(&probe_root);
        let probe_spec = RunSpec::new(vec![OsString::from("/bin/true")], probe_root);
        let backend = mayflybox::NamespaceBackend::new();
        let probe = backend.run(&probe_spec);
        if probe.outcome == Outcome::Task {
            bench("NamespaceBackend::run (/bin/true)", 20, || {
                let rep = backend.run(black_box(&probe_spec));
                black_box(rep);
            });
        } else {
            println!("NamespaceBackend::run (/bin/true)          skipped (userns unavailable in host kernel)");
        }
    }
    #[cfg(not(target_os = "linux"))]
    println!("NamespaceBackend::run (/bin/true)          skipped (Linux host required)");

    let _ = fs::remove_dir_all(&bench_dir);
}
