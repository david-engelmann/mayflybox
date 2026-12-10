# Bounds, Timeouts, and Signals

Every task runs with no artificial ceiling unless the caller specifies `--timeout`, `--max-cpu`, or `--max-memory` (`MF-13`).

## Configured limits

| Option | Minimum | Maximum | Enforcement mechanism |
| --- | --- | --- | --- |
| `--timeout` | `1` second | Whole `u64` | Host monotonic clock from init `started` stamp (`exit 125`, `outcome` `"harness_error"`) |
| `--max-cpu` | `1` second | `18446744073709551614` seconds | `RLIMIT_CPU` soft limit at N and hard limit at N + 1 between fork and exec (`SIGXCPU` or `SIGKILL`) |
| `--max-memory` | `16777216` bytes (`16 MiB`) | Whole `u64` | `RLIMIT_AS` byte ceiling between fork and exec |

## Exit and signal honesty

Normal task exits return the exact child status code (`0..255`). Tasks killed by a signal report `task_signal` with `task_exit_code` null and exit the CLI at `128 + signal`. Pre-prepare refusals, unknown backends, and host timeouts return exit `125` with `outcome` `"harness_error"`.
