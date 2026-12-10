---
name: mayflybox
description: Read-only Linux namespace sandbox preflight, root orphan audit, and MCP integration for mayflybox.
---

# Mayflybox Agent Skill

Use `mayflybox` to run untrusted single-task commands inside disposable Linux namespace sandboxes and inspect host readiness or sandbox roots safely before execution.

## Read-only inspection tools

Prefer read-only inspection first via CLI or MCP (`mayflybox mcp`).

1. Check platform capabilities and optional `--root` orphan residue with `mayflybox_doctor` or `mayflybox doctor --root <dir> --format json`.
2. Validate timeout, CPU, memory, environment allowlist names, and `--ro-bind` sources with `mayflybox_explain` or `mayflybox explain` before attempting any sandbox run.
3. Audit an existing run root directory for orphaned `run-*` directories, symlink traps, or `.mayfly-clean-*` markers with `mayflybox_inspect_root`.
4. List registered backends with `mayflybox_backends`.

## Isolation and host rules

- Never ask `mayflybox` MCP tools to execute commands or mutate `--root` directories because the MCP server is strictly read-only.
- Pass credentials or host variables selectively by variable name using `--allow-env KEY`, never by embedding secret values in arguments.
- Protect preflight hook pipelines with `examples/hooks/claude-pre-tool-use.py` and `examples/hooks/shell-wrapper.sh`.
- On macOS and Windows hosts, use `mayflybox doctor`, `mayflybox explain`, and `mayflybox mcp` for offline policy and bind validation while targeting Linux `x86_64` or `aarch64` hosts for namespace execution.
