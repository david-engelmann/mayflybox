#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 <version> <sha256sums-file>" >&2
  exit 1
fi

VERSION="${1#v}"
SUMS_FILE="$2"

lookup_sha() {
  local target="$1"
  local archive="mayflybox-v${VERSION}-${target}.tar.gz"
  local digest
  digest="$(awk -v file="$archive" '{ sub(/\r$/, ""); if ($2 == file || $2 == ("*" file) || $2 == ("./" file)) { print $1; exit } }' "$SUMS_FILE")"
  if [[ -z "$digest" ]]; then
    echo "error: missing SHA256 for $archive in $SUMS_FILE" >&2
    exit 1
  fi
  printf '%s' "$digest"
}

SHA_LINUX_ARM="$(lookup_sha aarch64-unknown-linux-gnu)"
SHA_LINUX_X64="$(lookup_sha x86_64-unknown-linux-gnu)"

cat <<EOF
class Mayflybox < Formula
  desc "Disposable Linux namespace sandbox for single-command agent tasks"
  homepage "https://david-engelmann.github.io/mayflybox/"
  version "${VERSION}"
  license "MIT"

  depends_on :linux

  on_arm do
    url "https://github.com/david-engelmann/mayflybox/releases/download/v${VERSION}/mayflybox-v${VERSION}-aarch64-unknown-linux-gnu.tar.gz"
    sha256 "${SHA_LINUX_ARM}"
  end

  on_intel do
    url "https://github.com/david-engelmann/mayflybox/releases/download/v${VERSION}/mayflybox-v${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "${SHA_LINUX_X64}"
  end

  def install
    bin.install "mayflybox"
    generate_completions_from_executable(bin/"mayflybox", "completions")
  end

  test do
    assert_match "mayflybox #{version}", shell_output("#{bin}/mayflybox --version")
    assert_match "\"default_backend\"", shell_output("#{bin}/mayflybox doctor --format json")
  end
end
EOF
