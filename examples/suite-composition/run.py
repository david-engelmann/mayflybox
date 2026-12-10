#!/usr/bin/env python3
"""End-to-end four-tool composition runner for the Autocode Runtime Safety Suite.

Demonstrates composing arvin, ironpost, nightlatch, and mayflybox without
shared runtime dependencies:
1. arvin gates run liveness and stage escalation (none -> kill).
2. ironpost evaluates proposed shell tool calls against an explicit policy.
3. nightlatch mints a short-TTL scoped capability and injects the credential
   only into the child invocation.
4. mayflybox executes the allowed call inside a fresh namespace sandbox with
   only allowlisted environment variables and incinerates the sandbox directory.
5. Pulling the arvin cutoff triggers nightlatch cutoff --run, revoking the
   grant so subsequent redemption fails with redeem_refused.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile


def resolve_tool(explicit: str | None, name: str) -> str:
    if explicit:
        return explicit
    env_override = os.environ.get(f"{name.upper()}_BIN")
    if env_override:
        return env_override
    found = shutil.which(name)
    if found:
        return found
    raise RuntimeError(f"{name} binary not found; pass --{name}-bin or add {name} to PATH")


def run_cmd(
    argv: list[str],
    *,
    env: dict[str, str],
    expected_rc: int | None = 0,
) -> subprocess.CompletedProcess[str]:
    proc = subprocess.run(
        argv,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    if expected_rc is not None and proc.returncode != expected_rc:
        raise RuntimeError(
            f"command {' '.join(argv)} exited {proc.returncode} (expected {expected_rc})\n"
            f"stdout={proc.stdout}\nstderr={proc.stderr}"
        )
    return proc


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="run.py",
        description="Run the four-tool Autocode suite composition verification.",
    )
    parser.add_argument("--arvin-bin", default=None)
    parser.add_argument("--ironpost-bin", default=None)
    parser.add_argument("--nightlatch-bin", default=None)
    parser.add_argument("--mayflybox-bin", default=None)
    parser.add_argument(
        "--require-sandbox",
        action="store_true",
        help="Fail instead of skipping if host blocks Linux user namespaces.",
    )
    ns = parser.parse_args(argv)

    arvin_bin = resolve_tool(ns.arvin_bin, "arvin")
    ironpost_bin = resolve_tool(ns.ironpost_bin, "ironpost")
    nightlatch_bin = resolve_tool(ns.nightlatch_bin, "nightlatch")
    mayflybox_bin = resolve_tool(ns.mayflybox_bin, "mayflybox")

    custody_phrase = f"ci-custody-{secrets.token_hex(12)}"
    cred_material = f"ci-cred-{secrets.token_hex(12)}"
    expected_digest = hashlib.sha256(cred_material.encode("utf-8")).hexdigest()
    run_id = f"run-suite-{os.getpid()}"

    env = dict(os.environ)
    env["NIGHTLATCH_PASSPHRASE"] = custody_phrase

    with tempfile.TemporaryDirectory(prefix="autocode-suite-") as tmp:
        root = Path(tmp)
        arvin_state = root / "arvin-state.json"
        vault_state = root / "nightlatch-vault.json"
        audit_log = root / "ironpost-audit.jsonl"
        policy_path = root / "ironpost-policy.json"
        sandbox_root = root / "sandboxes"
        sandbox_root.mkdir(parents=True, exist_ok=True)

        val_file = root / "enrolled.txt"
        val_file.write_text(f"{cred_material}\n", encoding="utf-8")

        host_input = root / "task.txt"
        host_input.write_text("suite-ro-bind-ok\n", encoding="utf-8")

        policy_path.write_text(
            json.dumps(
                {
                    "format": "ironpost-policy/1",
                    "default": "deny",
                    "rules": [
                        {
                            "id": "deny-rm",
                            "kind": "shell",
                            "action": "deny",
                            "reason": "destructive rm calls are denied",
                            "match": {"argv0": {"exact": "rm"}},
                        },
                        {
                            "id": "allow-sh",
                            "kind": "shell",
                            "action": "allow",
                            "reason": "sandboxed /bin/sh invocations are allowed",
                            "match": {"argv0": {"exact": "/bin/sh"}},
                        },
                    ],
                },
                indent=2,
            ),
            encoding="utf-8",
        )

        # 1. Initialize run gate in arvin and enroll + grant a single scoped credential in nightlatch.
        run_cmd(
            [
                arvin_bin,
                "--state",
                str(arvin_state),
                "register",
                "--proof-interval",
                "60",
                "--missed-limit",
                "5",
                "--soft-ceiling",
                "100",
                "--hard-ceiling",
                "200",
                run_id,
            ],
            env=env,
        )
        run_cmd(
            [arvin_bin, "--state", str(arvin_state), "prove", "--note", "init", run_id],
            env=env,
        )
        stage_out = run_cmd([arvin_bin, "--state", str(arvin_state), "stage", run_id], env=env).stdout.strip()
        assert stage_out == "stage none", f"unexpected initial stage: {stage_out!r}"
        print(f"1. arvin stage before execution -> {stage_out}")

        run_cmd(
            [
                nightlatch_bin,
                "--headless",
                "--state",
                str(vault_state),
                "--route",
                "passphrase",
                "enroll",
                "--name",
                "svc_api",
                "--value-file",
                str(val_file),
                "--scope",
                "api:call",
            ],
            env=env,
        )
        val_file.unlink()
        grant_proc = run_cmd(
            [
                nightlatch_bin,
                "--headless",
                "--state",
                str(vault_state),
                "grant",
                "--credential",
                "svc_api",
                "--scope",
                "api:call",
                "--ttl",
                "120",
                "--run",
                run_id,
            ],
            env=env,
        )
        grant_cap = json.loads(grant_proc.stdout)["token"]

        # 2. ironpost approves /bin/sh call and blocks rm call.
        allow_call = root / "call-allow.json"
        allow_call.write_text(
            json.dumps(
                {
                    "format": "ironpost-call/1",
                    "kind": "shell",
                    "argv": ["/bin/sh", "-c", "printf ok"],
                }
            ),
            encoding="utf-8",
        )
        dec_allow = json.loads(
            run_cmd(
                [
                    ironpost_bin,
                    "check",
                    "--policy",
                    str(policy_path),
                    "--log",
                    str(audit_log),
                    str(allow_call),
                ],
                env=env,
            ).stdout
        )
        assert dec_allow["decision"] == "allow", dec_allow
        print(f"2. ironpost allowed shell decision -> {dec_allow['decision']}")

        deny_call = root / "call-deny.json"
        deny_call.write_text(
            json.dumps(
                {
                    "format": "ironpost-call/1",
                    "kind": "shell",
                    "argv": ["rm", "-rf", "/etc"],
                }
            ),
            encoding="utf-8",
        )
        dec_deny = json.loads(
            run_cmd(
                [
                    ironpost_bin,
                    "check",
                    "--policy",
                    str(policy_path),
                    "--log",
                    str(audit_log),
                    str(deny_call),
                ],
                env=env,
                expected_rc=1,
            ).stdout
        )
        assert dec_deny["decision"] == "deny", dec_deny
        log_verify = run_cmd([ironpost_bin, "log", "--log", str(audit_log)], env=env)
        assert len(log_verify.stdout.strip().splitlines()) == 2, log_verify.stdout
        print(f"3. ironpost blocked destructive call -> {dec_deny['decision']} (audit verified)")

        # 3. Execute approved call through nightlatch exec -> mayflybox sandbox.
        guest_script = (
            'actual=$(printf "%s" "$SERVICE_CRED" | (sha256sum 2>/dev/null || shasum -a 256) | awk "{print \\$1}") && '
            'test "$actual" = "$1" && '
            'test -z "${NIGHTLATCH_PASSPHRASE:-}" && '
            'test "$MAYFLY_SANDBOX" = "namespace" && '
            'test "$(cat /inputs/task.txt)" = "suite-ro-bind-ok" && '
            'printf "verified" > /work/proof.txt && '
            'test "$(cat /work/proof.txt)" = "verified" && '
            'printf "SUITE_SANDBOX_OK\\n"'
        )
        exec_proc = run_cmd(
            [
                nightlatch_bin,
                "--headless",
                "--state",
                str(vault_state),
                "exec",
                "--source",
                "vault",
                "--token",
                grant_cap,
                "--scope",
                "api:call",
                "--env",
                "SERVICE_CRED",
                "--",
                mayflybox_bin,
                "run",
                "--root",
                str(sandbox_root),
                "--timeout",
                "10",
                "--ro-bind",
                f"{host_input}:/inputs/task.txt",
                "--allow-env",
                "SERVICE_CRED",
                "--allow-env",
                "PATH",
                "--",
                "/bin/sh",
                "-c",
                guest_script,
                "sh",
                expected_digest,
            ],
            env=env,
            expected_rc=None,
        )
        assert cred_material not in exec_proc.stdout
        assert cred_material not in exec_proc.stderr
        report = json.loads(exec_proc.stdout)
        if report["outcome"] == "task":
            assert exec_proc.returncode == 0, report
            assert report["task_exit_code"] == 0, report
            assert report["sandbox_removed"] is True, report
            assert "SUITE_SANDBOX_OK" in report["stdout_tail"], report
            assert cred_material not in report["stdout_tail"]
            print("4. nightlatch exec + mayflybox sandbox verified digest, isolated /work, and cleaned up")
        elif not ns.require_sandbox and (
            "not permitted" in (report.get("error") or "").lower()
            or "permission denied" in (report.get("error") or "").lower()
            or "uid_map" in (report.get("error") or "").lower()
            or "unshare is not available" in (report.get("error") or "").lower()
        ):
            print("4. host does not allow Linux user namespaces; skipped live box step")
        else:
            raise RuntimeError(f"mayflybox run failed unexpectedly (rc={exec_proc.returncode}): {report!r}")

        # 4. Kill run via arvin -> verify latched kill -> fire nightlatch cutoff -> confirm revocation.
        kill_out = run_cmd([arvin_bin, "--state", str(arvin_state), "pull", run_id], env=env).stdout.strip()
        assert kill_out.splitlines()[0] == "stage kill", kill_out
        run_cmd([arvin_bin, "--state", str(arvin_state), "prove", "--note", "late", run_id], env=env)
        latched = run_cmd([arvin_bin, "--state", str(arvin_state), "stage", run_id], env=env).stdout.strip()
        latched_lines = latched.splitlines()
        assert latched_lines and latched_lines[0] == "stage kill", latched
        latched = latched_lines[0]

        cutoff_json = json.loads(
            run_cmd(
                [
                    nightlatch_bin,
                    "--headless",
                    "--state",
                    str(vault_state),
                    "cutoff",
                    "--run",
                    run_id,
                ],
                env=env,
            ).stdout
        )
        assert cutoff_json["run_id"] == run_id, cutoff_json
        assert cutoff_json["grants_ended"] == 1, cutoff_json
        print(f"5. arvin pull -> {latched} triggered nightlatch cutoff -> grants_ended={cutoff_json['grants_ended']}")

        refused_proc = run_cmd(
            [
                nightlatch_bin,
                "--headless",
                "--format",
                "json",
                "--state",
                str(vault_state),
                "exec",
                "--source",
                "vault",
                "--token",
                grant_cap,
                "--scope",
                "api:call",
                "--env",
                "SERVICE_CRED",
                "--",
                "/bin/true",
            ],
            env=env,
            expected_rc=1,
        )
        err_json = json.loads(refused_proc.stderr)
        assert err_json["error"]["code"] == "redeem_refused", err_json
        assert "revoked" in err_json["error"]["message"].lower(), err_json
        print(f"6. post-cutoff redemption refused cleanly -> {err_json['error']['code']}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
