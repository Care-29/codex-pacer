#!/bin/sh
# Offline release visuals from production UI + synthetic read-only IPC, no screen capture.
set -eu
cd "$(dirname "$0")/.."
test "$(uname -s)" = Darwin
npm run build
fixture=$(mktemp -d -t pacer-public-media)
trap 'rm -rf "$fixture"' EXIT HUP INT TERM
mkdir -p docs/public-media
python3 - "$fixture" <<'PY'
from pathlib import Path
import re,sys
out=Path(sys.argv[1])
html=Path('dist/index.html').read_text()
js=(Path('dist')/re.search(r'src="/(assets/index-[^"]+\.js)"',html).group(1)).read_text().replace('</script','<\\/script')
css=(Path('dist')/re.search(r'href="/(assets/index-[^"]+\.css)"',html).group(1)).read_text()
mock=Path('tests/macos/panel_ui_fixture.js').read_text()
# Existing synthetic IPC harness, initialized with a clean example snapshot.
# All writes during this visual fixture are disabled and fail deterministically.
demo="""
const visualNow=1893499200; // fictional 2030-01-01, unrelated to account or capture time
fixture.quota={at:visualNow,five:72,week:58,five_reset:visualNow+7200,week_reset:visualNow+259200};
fixture.prefs=2;
fixture.projects=[{id:'codex:project:sample',name:'示例项目',roots:['/synthetic/sample']}];
threads.splice(0,threads.length,{id:'sample-thread',title:'示例对话',project:'codex:project:sample',updated:visualNow});
const offlineInvoke=window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke=(cmd,a={})=>{
 if(['live_save','live_cancel','live_ack','pause_plan','live_limits','set_capsule_prefs','live_refresh'].includes(cmd))
   throw Error('Public media fixture is read-only');
 return offlineInvoke(cmd,a);
};
"""
(out/'index.html').write_text("""<!doctype html><html><head><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:"><style>"""+css+"\n/* Settled states only: avoid suspended transitions in offscreen WebKit. */ * {transition-duration:0s!important;animation-duration:0.01ms!important;} </style></head><body><main id=root></main><script>"+mock+demo+"</script><script type=module>"+js+"</script></body></html>")
PY
xcrun clang -fobjc-arc -fblocks -framework Cocoa -framework QuartzCore -framework WebKit -framework ImageIO tests/macos/public_media_fixture.m -o "$fixture/capture"
"$fixture/capture" "$fixture/index.html" "$fixture"
# Remove incidental encoder metadata (including EXIF), not any image pixels.
python3 - "$fixture" <<'PYMEDIA'
from pathlib import Path
import struct,sys
for path in Path(sys.argv[1]).glob("*.png"):
    data=path.read_bytes()
    assert data.startswith(b"\x89PNG\r\n\x1a\n")
    out=bytearray(data[:8]); offset=8
    while offset<len(data):
        length,kind=struct.unpack_from(">I4s",data,offset)
        end=offset+12+length
        if kind not in (b"eXIf",b"tEXt",b"zTXt",b"iTXt",b"tIME"):
            out.extend(data[offset:end])
        offset=end
    path.write_bytes(out)
PYMEDIA
for name in 01-full-overview.png 02-full-settings.png 03-full-empty-form.png 04-full-example-form.png 06-window-walkthrough.gif 07-collapsed-window.png 08-minimized-ring.png; do
    test -s "$fixture/$name"
    cp "$fixture/$name" "docs/public-media/$name"
done
