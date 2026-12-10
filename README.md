# mayflybox

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/mayflybox-lockup-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/mayflybox-lockup-light.svg">
  <img alt="mayflybox overview" src="docs/media/mayflybox-lockup-dark.svg">
</picture>

Runs one command in a disposable directory with a scrubbed environment and the network off by default, mirrors the command's exit code, and deletes the directory when the command ends.

Mayflybox gives one autonomous agent task a single-shot Linux namespace sandbox (`x86_64` and `aarch64`), pivots onto a locked read-only host view with private writable `/work` and `/tmp` `tmpfs` mounts, prints one JSON `RunReport` with measured phase timings, and incinerates the sandbox directory across three independent cleanup layers. On Linux and macOS development hosts (and Windows under WSL2 Linux), `doctor`, `explain`, and stdio `mcp` subcommands validate bounds, `--ro-bind` paths, and orphan roots strictly read-only without creating directories or spawning children.

[![CI](https://github.com/david-engelmann/mayflybox/actions/workflows/ci.yml/badge.svg)](https://github.com/david-engelmann/mayflybox/actions/workflows/ci.yml) [![Portability](https://github.com/david-engelmann/mayflybox/actions/workflows/portability.yml/badge.svg)](https://github.com/david-engelmann/mayflybox/actions/workflows/portability.yml) [![Crates.io](https://img.shields.io/crates/v/mayflybox.svg)](https://crates.io/crates/mayflybox) [![Docs.rs](https://docs.rs/mayflybox/badge.svg)](https://docs.rs/mayflybox) [![Handbook](https://img.shields.io/badge/handbook-twelve--chapters-8b5cf6.svg)](https://david-engelmann.github.io/mayflybox/) [![Release v0.4.1](https://img.shields.io/github/v/release/david-engelmann/mayflybox)](https://github.com/david-engelmann/mayflybox/releases/tag/v0.4.1) [![Linux x86_64 and aarch64](https://img.shields.io/badge/linux-x86__64%20%7C%20aarch64-8b5cf6.svg)](Cargo.toml) [![License MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[Install](#install) | [Quickstart](#quickstart) | [Architecture](#architecture) | [Usage](#usage) | [MCP and Hooks](#mcp-and-hooks) | [Measurements](#measurements) | [Guides and examples](#guides-and-examples) | [Operator Guide](docs/GUIDE.md) | [Contributing](CONTRIBUTING.md) | [Contract](CONTRACT.md)

<picture>
  <img alt="mayflybox live terminal preflight and MCP demo" src="docs/media/demo.gif">
</picture>

## Scope and boundaries

| mayflybox does | mayflybox does not |
| --- | --- |
| Run one command in a fresh Linux namespace sandbox under a root you name, under its own init | Use a hypervisor, a micro-VM, or a GPU |
| Scrub the environment, passing only caller keys named with `--allow-env` | Decide whether a command may run, which is the `ironpost` question |
| Give the task a network namespace with only loopback down, unless `--net` opts in | Hold or release credentials, which is the `nightlatch` question |
| Run `doctor`, `explain`, `mcp`, and pre-prepare bind/bound checks across Linux and macOS | Execute Linux namespaces on macOS hosts without Linux |
| Remove the sandbox through supervisor, janitor pipe, and next-run orphan sweep | Let a task write to host system trees or plant `--ro-bind` symlinks |

If both the supervisor and the janitor die while a run is still killed before its provenance is written, an empty `run-<id>` directory can remain behind and needs manual removal, as `MF-12` notes.

## Install

Install the `mayflybox` CLI from Crates.io, `cargo-binstall`, the hardened SHA-256 verifying `install.sh` installer, the Linux Homebrew template at [packaging/homebrew/mayflybox.rb](packaging/homebrew/mayflybox.rb), or [the v0.4.1 GitHub Release](https://github.com/david-engelmann/mayflybox/releases/tag/v0.4.1) (`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` archives with `SHA256SUMS.txt` and SLSA build provenance attestations).

```sh
cargo install mayflybox
cargo binstall mayflybox
brew install david-engelmann/tap/mayflybox
curl -fsSL https://raw.githubusercontent.com/david-engelmann/mayflybox/v0.4.1/install.sh | sh
```

From a local checkout on any platform, build or install `mayflybox` and generate shell completions (`bash`, `zsh`, `fish`, or `powershell`).

```sh
git clone https://github.com/david-engelmann/mayflybox.git
cd mayflybox
cargo install --path .
mayflybox completions zsh > ~/.zfunc/_mayflybox
```

## Quickstart

Run one command inside a disposable Linux namespace sandbox under `--root /tmp/mayfly-runs`.

```sh
mayflybox run --root /tmp/mayfly-runs -- /bin/echo hello from the sandbox
```

```json
{
  "backend": "namespace",
  "run_id": "51a2b1241885",
  "sandbox_dir": "/tmp/mayfly-runs/run-51a2b1241885",
  "command": [
    "/bin/echo",
    "hello",
    "from",
    "the",
    "sandbox"
  ],
  "outcome": "task",
  "task_exit_code": 0,
  "task_signal": null,
  "error": null,
  "proc_mounted": false,
  "sandbox_removed": true,
  "timings_ms": {
    "prepare": 3.715,
    "start": 70.995,
    "task": 0.839,
    "teardown": 18.499,
    "total": 104.36
  },
  "stdout_tail": "hello from the sandbox\n",
  "stderr_tail": ""
}
```

From a fresh clone on Linux or macOS, run the bundled Rust quickstart example and Python walkthrough to verify backend resolution and pre-prepare validation (`timeout=0` and missing `--ro-bind` refusal) without needing Linux privileges on macOS.

```sh
cargo build -q --bin mayflybox
cargo run -q --example quickstart
python3 examples/sandbox_walkthrough.py --mayflybox-bin ./target/debug/mayflybox
```

## Architecture

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/how-it-works-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/how-it-works-light.svg">
  <img alt="mayflybox sandbox lifecycle" src="docs/media/how-it-works-dark.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/three-layer-teardown-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/three-layer-teardown-light.svg">
  <img alt="mayflybox three-layer teardown" src="docs/media/three-layer-teardown-dark.svg">
</picture>

Before creating any directory under `--root`, Mayflybox checks resource bounds and validates every `--ro-bind` source with `symlink_metadata`. On Linux (`x86_64` and `aarch64`), `NamespaceBackend` unshares `user`, `mnt`, `pid`, `uts`, `ipc`, and `net` namespaces, pivots onto locked read-only host trees paired with private `/work` and `/tmp` (`01777`) `tmpfs` mounts, clears every Linux capability, and cleans up across three independent layers.

| Phase | Isolation and lifecycle actions | Failure and cleanup behavior |
| --- | --- | --- |
| `1. Pre-prepare gate` | Validates `--timeout`, `--max-cpu`, `--max-memory`, and `--ro-bind` host sources before creating any dir | Bad CLI flags exit `2` and invalid binds exit `125` with zero residue |
| `2. PID 1 init` | Mounts `/work` and `/tmp` `tmpfs`, locks system trees read-only via `MOUNT_ATTR_RDONLY`, runs `pivot_root`, drops all caps | Mirrors task exit `0..255` or `128 + signal` and exits `125` on start error |
| `3. Three-layer teardown` | Supervisor deletes `run-<id>`, detached janitor handles `SIGKILL`, and next run sweeps orphaned dirs after `/proc` liveness check | Reports `sandbox_removed` and exact monotonic phase timings in JSON |

## Usage

Choose isolation options explicitly per task while leaving host secrets and networking isolated by default.

```sh
mayflybox run --root /tmp/mayfly-runs \
  --timeout 10 \
  --max-cpu 5 \
  --max-memory 268435456 \
  --allow-env PATH \
  --allow-env MAYFLY_DEMO_KEY \
  --ro-bind ./corpus:/inputs \
  -- /bin/cat /inputs/item.txt
```

- Pass `--net` only when the task must reach host networking rather than isolated loopback.
- Minimum floors stand at `1` second for `--timeout` and `--max-cpu` (maximum `18446744073709551614` seconds) and `16777216` bytes (`16 MiB`) for `--max-memory`.
- Exit codes follow three clean classes (`0..255` task exit, `128 + signal` signal death, `125` harness error, `2` CLI parse refusal with no JSON report).

## MCP and Hooks

Run read-only diagnostics, preflight checks, and stdio JSON-RPC 2.0 MCP tools identically across Linux and macOS (plus Windows via WSL2 Linux) without mutating directories or revealing caller environment values.

```sh
/plugin install mayflybox --marketplace david-engelmann/mayflybox
mayflybox doctor --root /tmp/mayfly-runs --format json
mayflybox explain --allow-env MAYFLY_DEMO_KEY --timeout 5 -- /bin/echo hi
mayflybox mcp-config --client claude
mayflybox mcp
```

- `mayflybox mcp` binds line length to `1 MiB`, rejects duplicate JSON object keys (`-32700`), rejects unknown tool arguments (`-32602`), and registers strictly read-only `mayflybox_doctor`, `mayflybox_backends`, `mayflybox_inspect_root`, and `mayflybox_explain`.
- Bundled agent manifests live in [.claude-plugin/plugin.json](.claude-plugin/plugin.json), [.codex-plugin/plugin.json](.codex-plugin/plugin.json), [.cursor-plugin/plugin.json](.cursor-plugin/plugin.json), and [skills/mayflybox/SKILL.md](skills/mayflybox/SKILL.md).
- Fail-closed hook recipes live in [examples/hooks/claude-pre-tool-use.py](examples/hooks/claude-pre-tool-use.py) and [examples/hooks/shell-wrapper.sh](examples/hooks/shell-wrapper.sh).

## Measurements

Reproduce host-side preflight and root inspection release benchmarks anywhere via `cargo run --release --example bench`.

| Operation (synthetic local release bench) | Mean latency | Throughput |
| --- | --- | --- |
| `explain_spec (pre-prepare + ro-bind)` | `28.55 us` | `35,024 ops/s` |
| `inspect_root (empty dir)` | `33.58 us` | `29,780 ops/s` |
| `inspect_root (40 runs + 40 markers)` | `945.38 us` | `1,058 ops/s` |
| `sweep_orphans_in (all inside grace)` | `424.62 us` | `2,355 ops/s` |
| `RunReport::to_json` | `1.94 us` | `515,347 ops/s` |

Full Linux namespace workload figures below were recorded across 25 repeated runs each on kernel `7.0.0-43-generic` (4 logical cores, `8124908 kB` RAM) on `2026-11-09` under shared fleet load and report medians and maxima directly from `RunReport` timings.

| Workload shape (`mayflybox run` on Linux) | Median total | Max total | Notes |
| --- | --- | --- | --- |
| `/bin/echo hello` (`25` runs vs `2.407 ms` bare host median) | `96.085 ms` | `193.599 ms` | Prepare `2.536 ms`, start `24.759 ms`, teardown `12.527 ms` medians |
| Compile C binary via `/usr/bin/cc -O2` inside `/work` | `438.56 ms` | `997.719 ms` | Task phase `383.241 ms` median (`891.954 ms` max) |
| Write + CRC32 checksum `64 MiB` on `tmpfs` `/work` | `297.502 ms` | `500.734 ms` | Task phase `208.677 ms` median (`339.421 ms` max) |
| Generate and `grep -r -l` across `1,000` files | `194.23 ms` | `357.673 ms` | Task phase `136.143 ms` median (`269.235 ms` max) |

## Optional composition

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/safety-stack-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/safety-stack-light.svg">
  <img alt="mayflybox safety stack" src="docs/media/safety-stack-dark.svg">
</picture>

Mayflybox is completely standalone with zero dependencies on sibling tools. In composed runtimes, [ironpost](https://github.com/david-engelmann/ironpost) evaluates tool-call policy before launch, [nightlatch](https://github.com/david-engelmann/nightlatch) redeems scoped credentials into `mayflybox run --allow-env`, [arvin](https://github.com/david-engelmann/arvin) escalates stalled runs along a deterministic cutoff ladder, and [hookdoctor](https://github.com/david-engelmann/hookdoctor) audits hook telemetry. Follow the runnable four-tool recipe in [Four-Tool Suite Composition](https://david-engelmann.github.io/mayflybox/suite-composition.html) ([book/src/suite-composition.md](book/src/suite-composition.md)) and [examples/suite-composition/run.py](examples/suite-composition/run.py).

## Guides and examples

- [Twelve-Chapter Operator Handbook](https://david-engelmann.github.io/mayflybox/) and [docs/GUIDE.md](docs/GUIDE.md) plus [docs/README.md](docs/README.md)
- [examples/README.md](examples/README.md), [examples/quickstart.rs](examples/quickstart.rs), [examples/sandbox_walkthrough.py](examples/sandbox_walkthrough.py), and [examples/bench.rs](examples/bench.rs)
- [CONTRACT.md](CONTRACT.md), [CHANGELOG.md](CHANGELOG.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [SECURITY.md](SECURITY.md)

## Status

The namespace backend works today on Linux `x86_64` and `aarch64`, and cross-platform `doctor`, `explain`, and `mcp` run on Linux and macOS (and Windows via WSL2 Linux). A run builds its sandbox, supervises the task, prints the report, and tears the sandbox down, and interrupting the command still tears the sandbox down.

Mayflybox is not a micro-VM and there is no hypervisor backend. Isolation rests on Linux namespaces and the prepared root with private `tmpfs` mounts at `/work` and `/tmp`, optional `--ro-bind` read-only mounts checked with `symlink_metadata`, and caller resource bounds, with no GPU support. Where the supervisor and janitor die unexpectedly, the next run under the same root sweeps the directory away once provenance matches and `/proc` confirms no live PID references it. Every Linux capture above was taken inside a user namespace that refused a fresh `proc` mount, leaving `proc_mounted` at `false` and `sandbox_removed` truthfully reported per run.

The contract lives in [CONTRACT.md](CONTRACT.md) alongside the complete suite record covering setup obligations `S1` to `S5` and obligations MF-1 to MF-21.

The local gate runs `cargo test`, `cargo run -p codepoint_scan`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo deny check advisories bans licenses sources`, `render_assets.py --check`, and `mdbook build book` on the exact final head before merge.

The seed commit of this repo is ca5df488b41c75114a08b752aaa0ed2eae255c92, verified against the staged seed on 2026-11-02.

## License

MIT. See [LICENSE](LICENSE).
