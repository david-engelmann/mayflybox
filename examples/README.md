# Mayflybox Examples

Every walkthrough in this directory creates a temporary sandbox root cleaned up on exit. On Linux hosts that permit unprivileged user namespaces both examples run a full isolated namespace sandbox task, and on macOS or restricted container hosts they verify backend resolution and pre-prepare bound and `--ro-bind` validation cleanly.

## 1. Rust library quickstart (`quickstart.rs`)

Resolves `NamespaceBackend`, verifies pre-prepare refusals for `timeout = 0` and missing `--ro-bind` sources with zero directory creation, and on Linux executes `/bin/cat` inside an isolated sandbox with a read-only input bind before verifying directory incineration.

```sh
cargo build -q --bin mayflybox
cargo run -q --example quickstart
```

```text
1. resolved backend=namespace
2. pre-prepare timeout=0 refused cleanly before directory creation
3. pre-prepare missing --ro-bind source refused cleanly
4. Linux namespace sandbox ran and incinerated cleanly
```

## 2. Python CLI sandbox walkthrough (`sandbox_walkthrough.py`)

Invokes `mayflybox --version`, verifies exit `2` on `--timeout 0` and exit `125` with a `harness_error` JSON `RunReport` on a missing `--ro-bind` source, and on Linux runs a task verifying `--ro-bind` and `--allow-env` environment scrubbing.

```sh
cargo build -q --bin mayflybox
python3 examples/sandbox_walkthrough.py
```

```text
1. mayflybox 0.3.0
2. --timeout 0 refused at CLI parse (exit 2)
3. missing --ro-bind source refused with harness_error (exit 125)
4. Linux sandbox task succeeded and incinerated directory
```
