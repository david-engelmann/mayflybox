#!/bin/sh
# Fail-closed supervisor wrapper validating a mayflybox command via `mayflybox explain` before launch.
set -eu

if [ "$#" -lt 2 ]; then
  echo "usage: $0 <root> [mayflybox-run-options...] -- <command> [args...]" >&2
  exit 2
fi

ROOT_DIR="$1"
shift

for arg in "$@"; do
  case "$arg" in
    --)
      break
      ;;
    --format|--format=*|--root|--root=*)
      echo "refusing launch: caller may not override --root or --format" >&2
      exit 2
      ;;
  esac
done

# Pre-flight validation using read-only `mayflybox explain`: fails closed if
# `mayflybox` is missing (exit 127), arguments are malformed (exit 2), or any
# bound or `--ro-bind` check fails (`allow_run` false or non-zero exit).
EXPLAIN_JSON="$(mayflybox explain --root "$ROOT_DIR" --format json "$@")"
case "$EXPLAIN_JSON" in
  *'"allow_run":true'*|*'"allow_run": true'*)
    ;;
  *)
    echo "refusing launch: mayflybox explain did not certify allow_run=true" >&2
    exit 1
    ;;
esac

exec mayflybox run --root "$ROOT_DIR" "$@"
