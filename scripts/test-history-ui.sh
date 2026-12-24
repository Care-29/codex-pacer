#!/bin/sh
# Offline WKWebView acceptance of the production UI with a strictly synthetic IPC.
set -eu
cd "$(dirname "$0")/.."
test "$(uname -s)" = Darwin
test -f dist/index.html || npm run build
fixture=$(mktemp -d -t pacer-history-ui)
trap 'rm -rf "$fixture"' EXIT HUP INT TERM
python3 - "$fixture" <<'PY'
from pathlib import Path
import re,sys
out=Path(sys.argv[1])
html=Path('dist/index.html').read_text()
js=(Path('dist')/re.search(r'src="/(assets/index-[^"]+\.js)"',html).group(1)).read_text().replace('</script','<\\/script')
css=(Path('dist')/re.search(r'href="/(assets/index-[^"]+\.css)"',html).group(1)).read_text()
mock=Path('tests/macos/history_ui_fixture.js').read_text()
(out/'index.html').write_text("""<!doctype html><html><head><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:"><style>"""+css+"</style></head><body><main id=root></main><script>"+mock+"</script><script type=module>"+js+"</script></body></html>")
PY
xcrun clang -fobjc-arc -framework Cocoa -framework WebKit tests/macos/history_ui_fixture.m -o "$fixture/check"
if test -n "${PACER_HISTORY_SCREENSHOTS:-}"; then
    mkdir -p "$PACER_HISTORY_SCREENSHOTS"
    "$fixture/check" "$fixture/index.html" "$PACER_HISTORY_SCREENSHOTS"
else
    "$fixture/check" "$fixture/index.html"
fi
