#!/bin/sh
# Native AppKit fixture only; no real workspace observation or Codex interaction.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d "${TMPDIR:-/tmp}/pacer-lifecycle.XXXXXX")
trap 'rm -f "$tmp/check"; rmdir "$tmp"' EXIT
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit \
  desktop/native/lifecycle.m tests/macos/lifecycle_fixture.m -o "$tmp/check"
"$tmp/check"
