# Four-Tool Suite Composition

Each tool in the Autocode Runtime Safety Suite holds one independent boundary and compiles without depending on the other three. Hosts that run untrusted agent actions compose them together so a single compromised prompt cannot retain ambient keys, bypass policy, burn unlimited budget, or modify host files.

## Control flow across one agent step

```text
agent proposal
  -> arvin stage <run>         (none | warn | throttle | cut tools | cut budget | kill)
  -> ironpost check            (allow | deny | rewrite -> canonical JSONL audit log)
  -> nightlatch exec --source  (redeem scoped capability or Doppler/GitHub token in-process)
  -> mayflybox run --allow-env (6 Linux namespaces, /work + /tmp tmpfs, 3-layer teardown)
```

When `arvin` escalates to `stage kill` through missed proofs, a hard spend ceiling, or `arvin pull`, the supervisor triggers `nightlatch cutoff --run` to revoke every active credential grant and tracked GitHub installation token for that run and stops launching `mayflybox`.

## Stage and decision matrix

| Stage or event | Tool | Observable output | Supervisor action |
| --- | --- | --- | --- |
| Healthy run proof | `arvin` | `stage none` | Proceed to call policy check |
| Allowed shell call | `ironpost` | `decision` set to `allow` | Launch child inside `mayflybox` |
| Destructive `rm` call | `ironpost` | `decision` set to `deny` | Block call before credential lookup |
| Scoped child run | `nightlatch` + `mayflybox` | `outcome` set to `task` and `sandbox_removed` true | Collect stdout and return report |
| Latched emergency stop | `arvin pull` | `stage kill` | Run `nightlatch cutoff --run` and halt |
| Post-cutoff retry | `nightlatch` | Exit `1` with error code `redeem_refused` | Reject stale token after cutoff |

## Runnable composition recipe

See [`examples/suite-composition/run.py`](https://github.com/david-engelmann/mayflybox/blob/main/examples/suite-composition/run.py) and its [example guide](https://github.com/david-engelmann/mayflybox/blob/main/examples/suite-composition/README.md). Every push and pull request runs this script end to end with `--require-sandbox` on `ubuntu-24.04` in [`.github/workflows/suite-composition.yml`](https://github.com/david-engelmann/mayflybox/blob/main/.github/workflows/suite-composition.yml).

```sh
python3 examples/suite-composition/run.py \
  --arvin-bin arvin \
  --ironpost-bin ironpost \
  --nightlatch-bin nightlatch \
  --mayflybox-bin ./target/release/mayflybox \
  --require-sandbox
```

Every released companion binary downloaded in that workflow is verified against its release `SHA256SUMS.txt` digest before execution, and `nightlatch` runs strictly in `--headless` mode without host D-Bus packages installed.
