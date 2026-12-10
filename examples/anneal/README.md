# Isolating `google/anneal` Inside `mayflybox`

This recipe pins to `google/anneal` release `anneal-v0.2.0-alpha.17` (`cargo-anneal` `0.2.0-alpha.17`) and contains untrusted Rust compilation (`rustc`, `build.rs`, and procedural macros) inside `mayflybox` while keeping Anneal's own Lean elaborator containment active.

## Why wrap `cargo anneal verify` in `mayflybox`

Anneal's Lean elaborator sandbox (`ExecSeal`) confines Lean preflight, elaboration, and audit, while `rustc`, `build.rs`, and procedural macros run outside Anneal's sandbox as the caller. Wrapping `cargo anneal verify` inside `mayflybox` places the entire verification run in a fresh six-namespace Linux box with loopback-only networking, a scrubbed environment, read-only toolchain and cache mounts, and a disposable `/work` directory.

## Two-phase execution

Phase one runs once on the host with networking enabled so `cargo anneal setup` can fetch and verify the pinned Lean toolchain archive into an explicit cache directory.

```sh
cargo install --locked cargo-anneal --version 0.2.0-alpha.17
XDG_CACHE_HOME=/tmp/anneal-cache cargo anneal setup
```

Phase two runs inside `mayflybox` without `--net`, binds `/tmp/anneal-cache` read-only (`--ro-bind`), writes `--artifacts` inside writable `/work`, and passes `--format json` to print Receipt Schema v3 output while mirroring Anneal's exit code (`0` on pass, `1` on proof failure).

```sh
./examples/anneal/run_anneal_in_mayflybox.sh --cache-home /tmp/anneal-cache verify
./examples/anneal/run_anneal_in_mayflybox.sh --cache-home /tmp/anneal-cache --fail-proof verify
./examples/anneal/run_anneal_in_mayflybox.sh --cache-home /tmp/anneal-cache probe-net
```

## Nested sandbox behavior and policy

Never pass or recommend `--allow-unsandboxed-elaboration`. The CI verification job in `.github/workflows/anneal-recipe.yml` runs on `ubuntu-24.04` (`x86_64`) and records which `ExecSeal` tier (`linux_bwrap` or `linux_landlock_seccomp`) activates inside `mayflybox` once verified against the real runner environment.
