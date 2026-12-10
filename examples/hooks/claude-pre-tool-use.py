#!/usr/bin/env python3
"""Claude Code PreToolUse hook guarding mayflybox --ro-bind safety and run-root integrity.

Reads JSON payloads from stdin, fails closed (exit 2) on malformed JSON or
non-object payloads, lexes shell segments cleanly (including $'...' ANSI-C
quotes, backslashes, quotes, and command substitutions), and denies calls that
attempt to plant or delete .mayfly-provenance/.mayfly-clean-* markers or invoke
mayflybox run with unsafe --ro-bind destinations or --net outside policy.
"""

from __future__ import annotations

import json
import os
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
RUN_ARTIFACT_RE = re.compile(
    r"(?:\.mayfly-provenance|\.mayfly-clean-|\.mayfly-\*|/(?:run-[^\s/]+))",
    re.IGNORECASE,
)
MUTATION_TOOLS = {
    "rm",
    "mv",
    "cp",
    "ln",
    "chmod",
    "chown",
    "truncate",
    "touch",
    "mkdir",
    "rmdir",
    "unlink",
    "mkfifo",
    "mknod",
    "dd",
    "shred",
    "install",
    "rsync",
    "sed",
    "awk",
    "perl",
    "tee",
    "python",
    "python3",
    "node",
    "ruby",
    "cat",
    "echo",
    "printf",
    "bash",
    "sh",
    "zsh",
}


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


def _lex_segments(command: str) -> tuple[list[list[str]], list[str]]:
    """Lex shell command into unquoted argv segments plus embedded substitutions."""
    segments: list[list[str]] = []
    substitutions: list[str] = []
    cur_tokens: list[str] = []
    cur_tok: list[str] = []
    has_tok = False
    i = 0
    n = len(command)

    def flush_tok() -> None:
        nonlocal cur_tok, has_tok
        if has_tok:
            cur_tokens.append("".join(cur_tok))
            cur_tok = []
            has_tok = False

    def flush_seg() -> None:
        nonlocal cur_tokens
        flush_tok()
        if cur_tokens:
            segments.append(cur_tokens)
            cur_tokens = []

    while i < n:
        ch = command[i]
        if ch in " \t\r":
            flush_tok()
            i += 1
        elif ch in ";\n":
            flush_seg()
            i += 1
        elif ch in ("&", "|"):
            flush_seg()
            if i + 1 < n and command[i + 1] == ch:
                i += 2
            else:
                i += 1
        elif ch == "#":
            if not has_tok and (i == 0 or command[i - 1] in " \t\r\n;|&("):
                while i < n and command[i] != "\n":
                    i += 1
            else:
                has_tok = True
                cur_tok.append(ch)
                i += 1
        elif ch == "$" and i + 1 < n and command[i + 1] == "'":
            has_tok = True
            i += 2
            while i < n:
                c = command[i]
                if c == "\\":
                    if i + 1 < n and command[i + 1] == "\n":
                        i += 2
                        continue
                    if i + 1 < n:
                        cur_tok.append(command[i + 1])
                        i += 2
                    else:
                        i += 1
                elif c == "'":
                    i += 1
                    break
                else:
                    cur_tok.append(c)
                    i += 1
        elif ch == "$" and i + 1 < n and command[i + 1] == "(":
            has_tok = True
            start = i + 2
            depth = 1
            j = start
            in_s = False
            in_d = False
            esc = False
            while j < n and depth > 0:
                c = command[j]
                if esc:
                    esc = False
                elif c == "\\" and not in_s:
                    esc = True
                elif c == "'" and not in_d:
                    in_s = not in_s
                elif c == '"' and not in_s:
                    in_d = not in_d
                elif not in_s and not in_d:
                    if c == "(":
                        depth += 1
                    elif c == ")":
                        depth -= 1
                j += 1
            inner = command[start : j - 1 if depth == 0 else j]
            substitutions.append(inner)
            cur_tok.append(f"$({inner})")
            i = j
        elif ch == "`":
            has_tok = True
            start = i + 1
            j = start
            esc = False
            while j < n:
                c = command[j]
                if esc:
                    esc = False
                elif c == "\\":
                    esc = True
                elif c == "`":
                    break
                j += 1
            inner = command[start:j]
            substitutions.append(inner)
            cur_tok.append(f"`{inner}`")
            i = j + 1 if j < n else j
        elif ch == "'":
            has_tok = True
            i += 1
            while i < n and command[i] != "'":
                cur_tok.append(command[i])
                i += 1
            if i < n:
                i += 1
        elif ch == '"':
            has_tok = True
            i += 1
            while i < n:
                c = command[i]
                if c == "\\":
                    if i + 1 < n and command[i + 1] == "\n":
                        i += 2
                        continue
                    if i + 1 < n:
                        cur_tok.append(command[i + 1])
                        i += 2
                    else:
                        i += 1
                elif c == '"':
                    i += 1
                    break
                elif c == "$" and i + 1 < n and command[i + 1] == "(":
                    cur_tok.append(c)
                    i += 1
                else:
                    cur_tok.append(c)
                    i += 1
        elif ch == "\\":
            if i + 1 < n and command[i + 1] == "\n":
                i += 2
                continue
            has_tok = True
            if i + 1 < n:
                cur_tok.append(command[i + 1])
                i += 2
            else:
                i += 1
        elif ch in ("(", ")"):
            flush_seg()
            i += 1
        else:
            has_tok = True
            cur_tok.append(ch)
            i += 1

    flush_seg()
    return segments, substitutions


def _is_unsafe_ro_bind(spec: str) -> str | None:
    if ":" not in spec:
        return "mayflybox --ro-bind must carry src:dest"
    src, dst = spec.split(":", 1)
    if not src or not dst.startswith("/"):
        return "mayflybox --ro-bind requires non-empty src and absolute sandbox dest"
    if any(ch in dst for ch in ("$", "`", "*", "?")):
        return "mayflybox --ro-bind destination cannot contain unexpanded shell variables or globs"
    parts = [p for p in dst.split("/") if p]
    if ".." in parts or "." in parts:
        return "mayflybox --ro-bind destination cannot contain dot or parent traversal segments"
    norm = "/" + "/".join(parts)
    if norm in RESERVED_BIND_DESTS:
        return f"mayflybox --ro-bind destination {norm} is reserved"
    for prefix in (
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
        "/.oldroot",
    ):
        if norm.startswith(prefix + "/"):
            return f"mayflybox --ro-bind destination {norm} overlaps reserved system tree {prefix}"
    return None


def _check_tokens(tokens: list[str]) -> str | None:
    if not tokens:
        return None

    # Redirect target checks across tokens (`> target`, `>>target`, `< target`).
    for idx, tok in enumerate(tokens):
        if re.match(r"^[0-9]*(?:>>?|<)(.+)$", tok):
            target = re.sub(r"^[0-9]*(?:>>?|<)", "", tok)
            if ARTIFACT_RE.search(target):
                return "direct shell manipulation of mayflybox provenance, markers, or run directories is blocked"
        if tok in {">", ">>", "<", "1>", "1>>", "2>", "2>>", "&>", "&>>"} and idx + 1 < len(tokens):
            if ARTIFACT_RE.search(tokens[idx + 1]):
                return "direct shell manipulation of mayflybox provenance, markers, or run directories is blocked"

    cmd_idx = 0
    while cmd_idx < len(tokens) and "=" in tokens[cmd_idx] and not tokens[cmd_idx].startswith("-"):
        key, _ = tokens[cmd_idx].split("=", 1)
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", key):
            cmd_idx += 1
            continue
        break
    if cmd_idx >= len(tokens):
        return None

    cmd_base = os.path.basename(tokens[cmd_idx])
    rest = tokens[cmd_idx + 1 :]
    if cmd_base in MUTATION_TOOLS:
        for tok in rest:
            if ARTIFACT_RE.search(tok) or RUN_ARTIFACT_RE.search(tok) or re.search(r"(?:^|/)run-[a-z0-9*?]+$", tok, re.IGNORECASE):
                return "direct shell manipulation of mayflybox provenance, markers, or run directories is blocked"

    if cmd_base == "mayflybox":
        i = 0
        while i < len(rest):
            arg = rest[i]
            if arg == "--":
                break
            if arg == "--net":
                return "mayflybox --net opts out of isolated loopback networking and is blocked by default policy"
            if arg.startswith("--ro-bind="):
                err = _is_unsafe_ro_bind(arg.split("=", 1)[1])
                if err is not None:
                    return err
            elif arg == "--ro-bind" and i + 1 < len(rest):
                err = _is_unsafe_ro_bind(rest[i + 1])
                if err is not None:
                    return err
                i += 1
            i += 1

    return None


def _evaluate_shell_command(command: str, depth: int = 0) -> str | None:
    if depth > 8:
        return "excessive shell substitution nesting is blocked"
    segments, substitutions = _lex_segments(command)
    for seg_tokens in segments:
        err = _check_tokens(seg_tokens)
        if err is not None:
            return err
    for sub in substitutions:
        err = _evaluate_shell_command(sub, depth + 1)
        if err is not None:
            return err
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
        command = str(tool_input.get("command") or "")
        return _evaluate_shell_command(command)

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
