# Examples

Runnable Rust, Python, benchmark, and hook recipes shipped with `mayflybox` (`v0.4.0`).

## Quickstarters

- [quickstart.rs](quickstart.rs) builds a `RunSpec`, tests pre-prepare validation on any host, and executes a disposable namespace task on Linux (`cargo run --example quickstart`).
- [sandbox_walkthrough.py](sandbox_walkthrough.py) exercises `mayflybox --version`, parse refusals, `--ro-bind` errors, and isolated execution on Linux (`python3 examples/sandbox_walkthrough.py`).
- [anneal/](anneal/README.md) isolates `google/anneal` (`anneal-v0.2.0-alpha.17`) inside `mayflybox` with network off, read-only `--ro-bind` cache, and `/work` artifacts (`./examples/anneal/run_anneal_in_mayflybox.sh`).

## Benchmarks and hooks

- [bench.rs](bench.rs) measures `explain_spec`, `inspect_root`, `sweep_orphans_in`, `RunReport` JSON serialization, and optional Linux namespace startup latency (`cargo run --release --example bench`).
- [claude-pre-tool-use.py](hooks/claude-pre-tool-use.py) guards `.mayfly-provenance`, `.mayfly-clean-*`, `--net`, and `--ro-bind` safety from Claude Code `PreToolUse` stdin JSON.
- [shell-wrapper.sh](hooks/shell-wrapper.sh) verifies `mayflybox explain --format json` certifies `allow_run` true before launching `mayflybox run`.
