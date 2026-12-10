# Four-Tool Suite Composition Example

This recipe demonstrates composing [arvin](https://github.com/david-engelmann/arvin), [ironpost](https://github.com/david-engelmann/ironpost), [nightlatch](https://github.com/david-engelmann/nightlatch), and [mayflybox](https://github.com/david-engelmann/mayflybox) together end to end while keeping every repository independent with zero mutual dependencies.

## What `run.py` verifies

1. Registers a run in `arvin`, submits an initial progress proof, confirms `stage none`, and enrolls and grants a short-lived capability in `nightlatch` tagged with the same `--run` identifier.
2. Evaluates two proposed tool calls through `ironpost`, admitting `/bin/sh` and blocking `rm -rf /etc`, then verifies both audit lines with `ironpost log`.
3. Launches the allowed shell command via `nightlatch exec` into `mayflybox run --allow-env SERVICE_CRED --allow-env PATH`, proving inside the sandbox that `SERVICE_CRED` matches the expected SHA-256 digest without appearing on CLI arguments, `NIGHTLATCH_PASSPHRASE` is absent, `/inputs/task.txt` is read-only bound, `/work/proof.txt` is isolated, and `sandbox_removed` returns true.
4. Pulls `arvin pull` to enter latched `stage kill`, confirms a late `arvin prove` cannot unlatch `stage kill`, triggers `nightlatch cutoff --run`, and asserts subsequent `nightlatch exec` fails with exit `1` and `redeem_refused`.

## Running locally

```sh
python3 examples/suite-composition/run.py \
  --arvin-bin arvin \
  --ironpost-bin ironpost \
  --nightlatch-bin nightlatch \
  --mayflybox-bin mayflybox \
  --require-sandbox
```

On non-Linux development hosts, omit `--require-sandbox` to run steps 1, 2, 3, 5, and 6 without a Linux kernel namespace. The [Suite Composition workflow](../../.github/workflows/suite-composition.yml) executes `--require-sandbox` on every push and pull request on `ubuntu-24.04`.
