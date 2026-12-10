class Mayflybox < Formula
  desc "Disposable Linux namespace sandbox for agent tasks with scrubbed env and JSON run reports"
  homepage "https://david-engelmann.github.io/mayflybox/"
  version "0.4.0"
  license "MIT"

  depends_on :linux

  on_arm do
    url "https://github.com/david-engelmann/mayflybox/releases/download/v#{version}/mayflybox-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
    sha256 "REPLACE_WITH_LINUX_ARM64_SHA256"
  end

  on_intel do
    url "https://github.com/david-engelmann/mayflybox/releases/download/v#{version}/mayflybox-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "REPLACE_WITH_LINUX_X86_64_SHA256"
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
