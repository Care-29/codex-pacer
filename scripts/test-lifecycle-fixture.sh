#!/bin/sh
# Native AppKit fixture only; no real workspace observation or Codex interaction.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d "${TMPDIR:-/tmp}/pacer-lifecycle.XXXXXX")
trap 'rm -f "$tmp/check"; rmdir "$tmp"' EXIT
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit \
  desktop/native/lifecycle.m tests/macos/lifecycle_fixture.m -o "$tmp/check"
"$tmp/check"
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework IOKit desktop/native/power.m tests/macos/power_fixture.m -o "$tmp/check"
"$tmp/check"
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore tests/macos/capsule_fixture.m -o "$tmp/check"
"$tmp/check"
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore tests/macos/capsule_window.m -o "$tmp/check"
"$tmp/check"
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore tests/macos/capsule_order.m -o "$tmp/check"
"$tmp/check"
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore tests/macos/capsule_preferences.m -o "$tmp/check"
"$tmp/check"
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore tests/macos/capsule_idle.m -o "$tmp/check"
"$tmp/check"
clang -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore tests/macos/capsule_morph.m -o "$tmp/check"
"$tmp/check"
