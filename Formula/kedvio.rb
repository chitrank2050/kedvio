# typed: false
# frozen_string_literal: true

# Homebrew Formula for Kedvio
class Kedvio < Formula
  desc "Local-first AI coding agent CLI tool manager with zero runtime overhead"
  homepage "https://github.com/chitrank2050/kedvio"
  version "0.1.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/chitrank2050/kedvio/releases/download/v#{version}/kedvio-aarch64-apple-darwin.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
  end

  def install
    bin.install "kedvio"
  end

  test do
    assert_match "kedvio", shell_output("#{bin}/kedvio --version")
  end
end
