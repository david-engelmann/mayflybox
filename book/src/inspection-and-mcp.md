# Cross-Platform Inspection and MCP

Unlike `mayflybox run` which isolates workloads on Linux `x86_64` and `aarch64`, the inspection and MCP subcommands run identically across Linux and macOS (and Windows via WSL2 Linux) without creating directories or spawning children (`MF-20`).

## CLI inspection commands

```sh
mayflybox doctor --root /tmp/mayfly-runs --format json
mayflybox explain --allow-env SCOPED_KEY --timeout 10 --ro-bind ./in:/inputs -- /bin/cat /inputs/file.txt
mayflybox mcp-config --client claude
mayflybox mcp
```

- `mayflybox doctor` reports host OS, architecture, Linux namespace readiness, and read-only orphan findings using `symlink_metadata` and a `256` byte provenance read ceiling.
- `mayflybox explain` validates bounds, backend registration, and `--ro-bind` rules, printing `allow_run` alongside allowlisted variable names without ever revealing environment values.

## Read-only stdio MCP server

`mayflybox mcp` reads bounded lines up to `1048576` bytes (`1 MiB`), rejects duplicate JSON object keys at every depth with `-32700`, rejects non-finite numeric or boolean JSON-RPC `id` values with `-32600`, enforces `additionalProperties` strictness with `-32602`, and registers only `mayflybox_doctor`, `mayflybox_backends`, `mayflybox_inspect_root`, and `mayflybox_explain`.
