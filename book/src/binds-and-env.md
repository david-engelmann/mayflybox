# Read-Only Binds and Environment Scrubbing

Mayflybox hides caller working trees and environment secrets by default while keeping read-only system runtime trees such as `/etc` and `/usr` mounted read-only (`MF-5`, `MF-6`, `MF-14`). Callers opt in to extra host inputs and environment variables selectively per run.

## Explicit read-only host mounts (`--ro-bind`)

```sh
mayflybox run --root /tmp/mayfly-runs \
  --ro-bind ./corpus:/inputs \
  --ro-bind ./policy.json:/work/ro/policy.json \
  -- /bin/cat /inputs/item.txt
```

Every `--ro-bind` pair undergoes two validation stages before any sandbox directory is prepared.

- Destination syntax rules require an absolute path with zero NUL bytes, zero `.` or `..` segments, no reserved system tree overlap (`/`, `/.oldroot`, `/proc`, `/dev`, `/sys`, `/usr`, `/etc`, `/bin`, `/sbin`, `/lib`, `/lib64`, `/tmp`, `/work`), and no duplicate or ancestor-descendant collision within the same run.
- Host source validation checks `symlink_metadata` directly so missing paths, symbolic links, FIFOs, sockets, and devices refuse at exit `125` with zero directory created.

## Environment scrubbing (`--allow-env`)

By default, only `PATH` from the caller environment enters the task, joined by `MAYFLY_SANDBOX=namespace` and `PYTHONCOERCECLOCALE=0`. Adding `--allow-env KEY` forwards that single variable cleanly without exposing sibling secrets through supervisor interpreters.
