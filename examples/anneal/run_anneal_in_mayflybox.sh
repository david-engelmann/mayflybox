#!/usr/bin/env bash
set -euo pipefail

# Isolate google/anneal (pinned anneal-v0.2.0-alpha.17) inside mayflybox.
# Phase 1 runs `cargo anneal setup` outside the box (network on).
# Phase 2 runs `cargo anneal verify --format json` inside mayflybox (network off)
# with the Anneal toolchain cache mounted read-only via --ro-bind and artifacts
# written inside /work. Remaps mayflybox's UID 0 to unprivileged UID 1000 via
# `unshare --user --map-user=1000 --map-group=1000 --setgroups=deny` so
# Anneal's own ExecSeal containment activates without `--allow-unsandboxed-elaboration`.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE="verify"
MUTATE_FAIL=0
DIRECT_UID0=0
MAYFLYBOX_BIN="${MAYFLYBOX_BIN:-mayflybox}"
SANDBOX_ROOT="${SANDBOX_ROOT:-/tmp/mayflybox-anneal}"
CRATE_DIR="${CRATE_DIR:-$SCRIPT_DIR/fixture}"
ANNEAL_CACHE_HOME="${ANNEAL_CACHE_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}}"

while [ "$#" -gt 0 ]; do
  case "$1" in
    setup|verify|probe-net)
      MODE="$1"
      shift
      ;;
    --fail-proof)
      MUTATE_FAIL=1
      shift
      ;;
    --direct-uid0)
      DIRECT_UID0=1
      shift
      ;;
    --sandbox-root)
      SANDBOX_ROOT="$2"
      shift 2
      ;;
    --crate-dir)
      CRATE_DIR="$2"
      shift 2
      ;;
    --cache-home)
      ANNEAL_CACHE_HOME="$2"
      shift 2
      ;;
    *)
      echo "unknown option: $1" >&2
      exit 2
      ;;
  esac
done

mkdir -p "$ANNEAL_CACHE_HOME"

if [ "$MODE" = "setup" ]; then
  XDG_CACHE_HOME="$(realpath "$ANNEAL_CACHE_HOME")" exec cargo anneal setup
fi

mkdir -p "$SANDBOX_ROOT"
CACHE_REAL="$(realpath "$ANNEAL_CACHE_HOME")"
CRATE_REAL="$(realpath "$CRATE_DIR")"
CARGO_ANNEAL_PATH="$(realpath "$(command -v cargo-anneal)")"
CARGO_BIN_REAL="$(realpath "$(dirname "$CARGO_ANNEAL_PATH")")"
PROBE_SRC_REAL="$(realpath "$SCRIPT_DIR/probe_build.rs")"

BIND_ARGS=(
  --ro-bind "$CACHE_REAL:/anneal-cache"
  --ro-bind "$CRATE_REAL:/crate"
  --ro-bind "$CARGO_BIN_REAL:/opt/cargo-bin"
)

if command -v rustup >/dev/null 2>&1; then
  RUSTUP_DIR="$(rustup show home 2>/dev/null || true)"
  if [ -n "$RUSTUP_DIR" ] && [ -d "$RUSTUP_DIR" ]; then
    BIND_ARGS+=(--ro-bind "$(realpath "$RUSTUP_DIR"):/opt/rustup")
  fi
fi

if [ "$MODE" = "probe-net" ]; then
  BIND_ARGS+=(--ro-bind "$PROBE_SRC_REAL:/probe-src/build.rs")
  exec "$MAYFLYBOX_BIN" run \
    --root "$SANDBOX_ROOT" \
    --timeout 120 \
    "${BIND_ARGS[@]}" \
    -- /bin/sh -eu -c '
      mkdir -p /work/home /work/cargo-home /work/crate /work/target
      cp -R /crate/. /work/crate
      cp /probe-src/build.rs /work/crate/build.rs
      export HOME=/work/home
      export CARGO_HOME=/work/cargo-home
      if [ -d /opt/rustup ]; then
        export RUSTUP_HOME=/opt/rustup
      fi
      export CARGO_TARGET_DIR=/work/target
      export TMPDIR=/tmp
      export PATH="/opt/cargo-bin:/usr/local/bin:/usr/bin:/bin"
      cargo check --offline --manifest-path /work/crate/Cargo.toml
    '
fi

INNER_MUTATE=""
if [ "$MUTATE_FAIL" = "1" ]; then
  INNER_MUTATE='printf "pub fn zero() -> u64 {\n    1\n}\n" > /work/crate/src/lib.rs'
fi

VERIFY_BODY='
  mkdir -p /work/home /work/cargo-home /work/crate
  cp -R /crate/. /work/crate
  '"$INNER_MUTATE"'
  export HOME=/work/home
  export CARGO_HOME=/work/cargo-home
  if [ -d /opt/rustup ]; then
    export RUSTUP_HOME=/opt/rustup
  fi
  export XDG_CACHE_HOME=/anneal-cache
  export CARGO_TARGET_DIR=/work/target
  export TMPDIR=/tmp
  export PATH="/opt/cargo-bin:/usr/local/bin:/usr/bin:/bin"
  set +e
  cargo-anneal verify --request /work/crate/request.json --artifacts /work/artifacts --format json > /work/receipt.json
  rc=$?
  set -e
  python3 -c '\''
import json, sys
raw = open("/work/receipt.json", "rb").read()
try:
    data = json.loads(raw)
except Exception:
    sys.stdout.buffer.write(raw)
    sys.exit(0)
compact = json.dumps(data, separators=(",", ":"))
if len(compact) <= 3900:
    print(compact)
else:
    summary = {
        "schema_version": data.get("schema_version"),
        "status": data.get("status"),
        "elaboration_sandbox": data.get("elaboration_sandbox"),
        "taint_reasons": data.get("taint_reasons"),
        "deferred": data.get("deferred"),
        "truncated_for_stdout_tail": True,
        "full_receipt_bytes": len(raw),
    }
    print(json.dumps(summary, separators=(",", ":")))
'\''
  exit "$rc"
'

if [ "$DIRECT_UID0" = "1" ]; then
  exec "$MAYFLYBOX_BIN" run \
    --root "$SANDBOX_ROOT" \
    --timeout 120 \
    "${BIND_ARGS[@]}" \
    -- /bin/sh -eu -c "$VERIFY_BODY"
fi

exec "$MAYFLYBOX_BIN" run \
  --root "$SANDBOX_ROOT" \
  --timeout 120 \
  "${BIND_ARGS[@]}" \
  -- unshare --user --map-user=1000 --map-group=1000 --setgroups=deny -- /bin/sh -eu -c "$VERIFY_BODY"
