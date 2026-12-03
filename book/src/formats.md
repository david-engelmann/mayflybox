# Wire Formats and CLI Reference

## Preserved guest environment markers

While the host crate and CLI binary are named `mayflybox`, in-sandbox guest markers remain unchanged under `MF-18` so tasks and parsers stay compatible (`hostname` `mayfly`, `MAYFLY_SANDBOX=namespace`, `backend` set to `namespace`, `.mayfly-provenance`, `.mayfly-clean-`, and `MAYFLY_INTERNAL_TOKEN`).

## CLI reference

```sh
mayflybox --version
mayflybox completions <bash|zsh|fish|powershell>
mayflybox run --root <dir> [--backend namespace] [--net] [--allow-env KEY ...] [--ro-bind SRC:DST ...] [--timeout SEC] [--max-cpu SEC] [--max-memory BYTES] -- <cmd> [args...]
```

## JSON `RunReport` fields

Every `mayflybox run` execution with valid CLI syntax prints a single JSON object containing `backend`, `run_id`, `sandbox_dir`, `command`, `outcome` (`"task"` or `"harness_error"`), `task_exit_code`, `task_signal`, `error`, `proc_mounted`, `sandbox_removed`, `timings_ms` (`prepare`, `start`, `task`, `teardown`, `total`), `stdout_tail`, and `stderr_tail`.
