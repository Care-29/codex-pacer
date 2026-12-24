#!/usr/bin/env python3
"""Opt-in Pacer diagnostic: observe an existing desktop and detached account only.
No thread RPCs, message content, login refresh, GUI launch, database or output files.
This executable intentionally cannot produce permission to send.
"""
import json
import math
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / 'spikes/m0'))
from probe import Sidecar

APP_QUERY = '''ObjC.import('AppKit'); const xs=$.NSRunningApplication.runningApplicationsWithBundleIdentifier('com.openai.codex'); const n=Number(xs.count); if(n!==1){JSON.stringify({count:n})}else{const a=xs.objectAtIndex(0);const b=$.NSBundle.bundleWithURL(a.bundleURL);JSON.stringify({count:1,pid:Number(a.processIdentifier),launched:Number(a.launchDate.timeIntervalSince1970),bundle:ObjC.unwrap(a.bundleURL.path),version:ObjC.unwrap(b.objectForInfoDictionaryKey('CFBundleShortVersionString'))})}'''


def desktop():
    data = json.loads(subprocess.check_output(
        ['/usr/bin/osascript', '-l', 'JavaScript', '-e', APP_QUERY],
        text=True, timeout=5, stderr=subprocess.DEVNULL))
    if (data.get('count') != 1 or not isinstance(data.get('pid'), int)
            or data['pid'] <= 0 or not data.get('launched') or not data.get('bundle')):
        return None
    return data


class ProbeUnavailable(RuntimeError):
    """Only the local stage, never a raw RPC error or account value."""
    pass


class AccountOnly(Sidecar):
    methods = frozenset(('initialize', 'account/read', 'account/rateLimits/read'))
    read_timeout = 25

    def __init__(self, desktop_info):
        super().__init__()
        self.exe = pathlib.Path(desktop_info['bundle']) / 'Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex'

    def __enter__(self):
        if not self.exe.is_file():
            raise FileNotFoundError()
        self.process = subprocess.Popen([str(self.exe), 'app-server', '--listen', 'stdio://'],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, bufsize=0)
        return self

    def read(self, method, params):
        try:
            return super().read(method, params)
        except (TimeoutError, EOFError, BufferError, OSError):
            raise ProbeUnavailable(method) from None

    def __exit__(self, *_):
        # Only the exact Popen child created above, never a host daemon or GUI.
        p = self.process
        try:
            p.stdin.close()
            p.stdout.close()
        finally:
            try:
                p.wait(timeout=2)
            except subprocess.TimeoutExpired:
                p.terminate()
                try:
                    p.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait(timeout=3)


def normalized(result, now):
    group = result.get('rateLimitsByLimitId')
    bucket = (group or {}).get('codex') if group else result.get('rateLimits')
    if not isinstance(bucket, dict) or bucket.get('limitId') not in (None, 'codex'):
        return None
    out = {}
    for k in ('primary', 'secondary'):
        val = bucket.get(k) or {}
        w, used, reset = (val.get(n) for n in ('windowDurationMins', 'usedPercent', 'resetsAt'))
        if (type(w) is not int or w not in (300, 10080) or w in out or
                type(used) not in (int, float) or not math.isfinite(used) or not 0 <= used <= 100
                or type(reset) is not int or not now < reset < 10**10):
            return None
        out[w] = {'remainingPercent': 100-used, 'expectedResetAt': reset}
    return out if set(out) == {300, 10080} else None


def run(observe=desktop, sidecar=AccountOnly, clock=time.time):
    base = {'authority':'detached_read_only', 'canSend':False, 'resetObserved':False}
    first = observe()
    if first is None:
        return dict(base, status='no_unique_running_desktop')
    with sidecar(first) as rpc:
        rpc.initialize()
        def sample():
            who = rpc.read('account/read', {'refreshToken':False})
            if (who.get('account') or {}).get('type') != 'chatgpt' or not who.get('userId'):
                return None
            q = rpc.read('account/rateLimits/read', {'excludeResetCreditDetails':True})
            if not q.get('accountId'):
                return None
            return (who['userId'], q['accountId'], normalized(q, int(clock())))
        a, b = sample(), sample()
    if a is None or b is None or not a[2] or not b[2]:
        return dict(base, status='account_or_quota_unavailable')
    if observe() != first or a[:2] != b[:2]:
        return dict(base, status='identity_or_desktop_changed')
    return dict(base, status='detached_sample_ok', desktopVersion=first['version'],
                sampledAt=int(clock()), windows=b[2], desktopAccountBinding='not_proven')


if __name__ == '__main__':
    try:
        result = run()
    except ProbeUnavailable as err:
        result = {'status':'read_unavailable', 'stage':str(err), 'canSend':False}
    except (OSError, ValueError, RuntimeError, TimeoutError, EOFError, BufferError, subprocess.SubprocessError) as err:
        result = {'status':'read_unavailable', 'reason':type(err).__name__, 'canSend':False}
    print(json.dumps(result, ensure_ascii=False))
    sys.exit(0 if result['status']=='detached_sample_ok' else 1)
