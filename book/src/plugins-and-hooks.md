# Agent Plugins and Fail-Closed Hooks

Repository manifests and hook examples wire `mayflybox` safely into autonomous agent clients (`MF-20`).

## Client manifests and skill package

- `.claude-plugin/plugin.json` registers the read-only `mayflybox mcp` server and skill directory for Claude Code.
- `.codex-plugin/plugin.json` configures Codex CLI integration with verified security links and preview screenshots.
- `.cursor-plugin/plugin.json` enables Cursor MCP discovery.
- `skills/mayflybox/SKILL.md` provides agent instructions prioritizing `mayflybox_doctor`, `mayflybox_explain`, and `mayflybox_inspect_root`.

## Fail-closed wrapper and Claude hook

- `examples/hooks/claude-pre-tool-use.py` reads hook JSON from stdin, exits `2` on invalid JSON or non-object payloads, blocks direct edits or shell manipulation of `.mayfly-provenance`, `.mayfly-clean-*`, and `run-*` artifacts, and blocks `--net` or unsafe `--ro-bind` destinations.
- `examples/hooks/shell-wrapper.sh` invokes `mayflybox explain --format json` first and refuses execution unless `allow_run` resolves true.
