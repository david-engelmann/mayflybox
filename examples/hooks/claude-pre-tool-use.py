#!/usr/bin/env python3
"""Claude Code PreToolUse hook guarding mayflybox --ro-bind safety and run-root integrity.

Reads JSON payloads from stdin, fails closed (exit 2) on malformed JSON or
non-object payloads, inspects each shell segment independently across pipes,
chains, background operators, and command substitutions, and denies calls that
attempt to plant or delete .mayfly-provenance/.mayfly-clean-* markers or invoke
mayflybox run with unsafe --ro-bind destinations or network opt-ins outside policy.
"""

from __future__ import annotations

import json
import re
import sys

RESERVED_BIND_DESTS = {
    "/",
    "/.oldroot",
    "/proc",
    "/dev",
    "/sys",
    "/usr",
    "/etc",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/tmp",
    "/work",
}
ARTIFACT_RE = re.compile(r"(\.mayfly-provenance|\.mayfly-clean-)", re.IGNORECASE)
SHELL_MUTATION_RE = re.compile(
    r"(?:\b(?:rm|mv|cp|ln|chmod|chown|truncate|touch|mkdir|sed|awk|perl|tee|python3?|cat|echo|printf)\b[^#\n]*(?:\.mayfly-provenance|\.mayfly-clean-|\brun-[a-z0-9]{4,}\b)|(?:^|\s|;|\||&|[0-9]*)(?:>>?|<)\s*['\"]?[^\s'\";|&]*(?:\.mayfly-provenance|\.mayfly-clean-))"
)
UNSAFE_MAYFLY_FLAG_RE = re.compile(
    r"(?:^|[\s;|&(`$=])(?:\S*/)?mayflybox\b[^;&|\n`]*?(?:\s--net\b|--ro-bind\b)"
)
RO_BIND_ARG_RE = re.compile(r"--ro-bind(?:=|\s+)([^\s'\"]+|'[^']*'|" r'"[^"]*")')
SEGMENT_SPLIT_RE = re.compile(r"\s*(?:&&|\|\||[;|&|\n])\s*")


def deny(reason: str) -> int:
    payload = {
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }
    }
    sys.stdout.write(json.dumps(payload) + "\n")
    return 0


def _strip_shell_comment(segment: str) -> str:
    in_single = False
    in_double = False
    escaped = False
    for idx, ch in enumerate(segment):
        if escaped:
            escaped = False
            continue
        if ch == "\\" and not in_single:
            escaped = True
            continue
        if ch == "'" and not in_double:
            in_single = not in_single
        elif ch == '"' and not in_single:
            in_double = not in_double
        elif ch == "#" and not in_single and not in_double and (idx == 0 or segment[idx - 1].isspace()):
            return segment[:idx].strip()
    return segment.strip()


def _is_unsafe_ro_bind(spec: str) -> str | None:
    cleaned = spec.strip().strip("'\"")
    if ":" not in cleaned:
        return "mayflybox --ro-bind must carry src:dest"
    src, dst = cleaned.split(":", 1)
    if not src or not dst.startswith("/"):
        return "mayflybox --ro-bind requires non-empty src and absolute sandbox dest"
    parts = [p for p in dst.split("/") if p]
    if ".." in parts or "." in parts:
        return "mayflybox --ro-bind destination cannot contain dot or parent traversal segments"
    norm = "/" + "/".join(parts)
    if norm in RESERVED_BIND_DESTS:
        return f"mayflybox --ro-bind destination {norm} is reserved"
    for prefix in ("/proc", "/dev", "/sys", "/usr", "/etc", "/bin", "/sbin", "/lib", "/lib64", "/tmp", "/.oldroot"):
        if norm.startswith(prefix + "/"):
            return f"mayflybox --ro-bind destination {norm} overlaps reserved system tree {prefix}"
    return None


def evaluate_hook_event(event: object) -> str | None:
    if not isinstance(event, dict):
        raise ValueError("hook payload must be a JSON object")

    tool_name = str(event.get("tool_name", "")).strip()
    tool_input = event.get("tool_input")
    if tool_input is None:
        tool_input = {}
    if not isinstance(tool_input, dict):
        raise ValueError("tool_input must be a JSON object")

    if tool_name in {"Edit", "MultiEdit", "Write"}:
        path = str(tool_input.get("file_path") or tool_input.get("path") or "")
        if ARTIFACT_RE.search(path):
            return "direct edits to mayflybox provenance or clean-marker artifacts are blocked"
        return None

    if tool_name == "Bash":
        command = str(event["tool_input"].get("command") or "")
        for raw_seg in SEGMENT_SPLIT_RE.split(command):
            seg = _strip_shell_comment(raw_seg)
            if not seg:
                continue
            unquoted = seg.replace("'", "").replace('"', "")
            if SHELL_MUTATION_RE.search(unquoted):
                return "direct shell manipulation of mayflybox provenance, markers, or run directories is blocked"
            if re.search(r"(?:^|[\s;|&(`$=])(?:\S*/)?mayflybox\b", unquoted):
                if UNSAFE_MAYFLY_FLAG_RE.search(unquoted) and re.search(r"(?:^|\s)--net(?:\s|$)", unquoted):
                    return "mayflybox --net opts out of isolated loopback networking and is blocked by default policy"
                for m in RO_BIND_ARG_RE.finditer(seg):
                    err = _is_unsafe_ro_bind(m.group(1))
                    if err is not None:
                        return err

    return None


def main() -> int:
    raw = sys.stdin.read()
    try:
        event = json.loads(raw)
        reason = evaluate_hook_event(event)
    except Exception as exc:
        sys.stderr.write(f"error: malformed Claude PreToolUse payload ({exc})\n")
        return 2

    if reason is not None:
        return deny(reason)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
