# Mayflybox Operator Handbook

Mayflybox (`v0.4.1`, formerly `mayfly`) is a disposable Linux namespace sandbox harness for single-command autonomous agent tasks, shipped as a standalone Rust library and single-binary CLI (`mayflybox`).

Given a managed `--root` directory and a command, `mayflybox` validates resource bounds and `--ro-bind` sources before creating any directory, spawns an isolated six-namespace Linux sandbox (`x86_64` and `aarch64`) with private writable `/work` and `/tmp` `tmpfs` mounts and an empty capability set, prints one JSON `RunReport` with phase timings, mirrors the task exit code, and incinerates the directory through three cleanup layers.

## Install on Linux in one command

```sh
cargo install mayflybox
cargo binstall mayflybox
brew install david-engelmann/tap/mayflybox
curl -fsSL https://raw.githubusercontent.com/david-engelmann/mayflybox/v0.4.1/install.sh | sh
```

## Quick links

- [Operator Guide](./guide.md) for filesystem layout, `--ro-bind`, `--allow-env`, resource bounds, and cleanup layers.
- [Architecture and Guarantees](./architecture.md) for `pivot_root`, `MOUNT_ATTR_RDONLY` locking, PID 1 init, janitor, and orphan sweep.
- [Wire Formats and CLI Reference](./formats.md) for the JSON `RunReport` schema, preserved in-sandbox `mayfly` guest markers, and CLI flags.
- [Cross-Platform Inspection and MCP](./inspection-and-mcp.md) for non-mutating `mayflybox doctor`, `mayflybox explain`, and stdio JSON-RPC `mayflybox mcp`.
- [Agent Plugins and Fail-Closed Hooks](./plugins-and-hooks.md) for Claude Code, Codex CLI, Cursor, and shell preflight wrappers.
- [Shell Completions and Defense-in-Depth Integration](./integration.md) for `mayflybox completions` and composition with `arvin`, `ironpost`, and `nightlatch`.
- [Security Model and Verification](./security.md) for namespace isolation boundaries, archive checksum verification, and private disclosure.
