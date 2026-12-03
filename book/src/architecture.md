# Architecture and Guarantees

## Pre-prepare validation and namespace isolation

Before creating any `run-<id>` directory under `--root`, `mayflybox` checks `--timeout`, `--max-cpu`, `--max-memory`, and every `--ro-bind` host source via `symlink_metadata` (rejecting symlinks, FIFOs, sockets, and device nodes).

On Linux (`x86_64` and `aarch64`), `NamespaceBackend` unshares isolated `user`, `mnt`, `pid`, `uts`, `ipc`, and loopback-only `net` namespaces (unless `--net` opts into host networking), mounts dedicated private writable `tmpfs` instances on `/work` and `/tmp` (`01777`), recursively locks `/usr`, `/etc`, `/bin..`, and `--ro-bind` mounts read-only, executes `pivot_root` and detaches the old root, drops all capabilities from the task's bounding, effective, permitted, inheritable, and ambient sets, and supervises the task under PID 1 init.

## Three-layer incineration

1. **Supervisor teardown** removes `run-<id>` on normal exit, timeout, `SIGINT`, or `SIGTERM`.
2. **Detached janitor** watches the runner pipe, checks the clean marker token, and sweeps `run-<id>` if the supervisor dies by `SIGKILL`.
3. **Next-run orphan sweep** checks born provenance and `/proc` liveness before preparing a new sandbox under `--root` and removes stale orphans (while documenting `MF-12`'s honest limit if both supervisor and janitor die before born provenance is written).
