# Isolating Google Anneal (`anneal-v0.2.0-alpha.17`)

Anneal (`google/anneal`, pinned at `anneal-v0.2.0-alpha.17`) formally verifies Rust crates with Lean 4 while isolating Lean elaboration inside `ExecSeal` (`linux_bwrap` or `linux_landlock_seccomp`). As Anneal's alpha guide notes, `rustc`, `build.rs`, and procedural macros still execute outside Anneal's elaborator sandbox on the build host. Running `cargo anneal verify` inside `mayflybox` supplies the missing OS containment boundary around untrusted crates without adding any dependency on `anneal` to `mayflybox`.

## Two-step containment layout

1. Run `cargo anneal setup` outside `mayflybox` with network access enabled so the pinned Lean toolchain and capture binaries download once into an explicit `XDG_CACHE_HOME` directory.
2. Invoke `mayflybox run` without `--net`, bind the cache directory read-only via `--ro-bind`, bind the crate read-only and copy mutable workspace inputs into `/work`, pass `--artifacts /work/artifacts` inside disposable `tmpfs`, and run `cargo anneal verify --format json`.

```sh
XDG_CACHE_HOME=/tmp/anneal-cache cargo anneal setup
./examples/anneal/run_anneal_in_mayflybox.sh --cache-home /tmp/anneal-cache verify
```

Because `mayflybox` unshares the network namespace without `--net`, any outbound TCP socket opened from `build.rs`, a procedural macro, or `rustc` fails inside the sandbox before reaching the network. Because `mayflybox` mirrors child exit status cleanly, passing proofs exit `0` and failing proofs exit `1`.

## Nested elaborator containment inside `mayflybox`

Never pass or recommend `--allow-unsandboxed-elaboration` inside this recipe. Inside `mayflybox`, `cargo-anneal` still selects its fail-closed `ExecSeal` elaborator containment (`linux_bwrap` or `linux_landlock_seccomp` in Receipt Schema v3 `elaboration_sandbox`), failing closed if neither tier works rather than silently running unsandboxed. Live `ubuntu-24.04` `x86_64` verification in `.github/workflows/anneal-recipe.yml` records the active tier directly from the receipt.
