#!/usr/bin/env python3
"""Release binary, isolated in-memory fixture runs; no real account or Codex tasks."""
import argparse, csv, json, os, pathlib, re, statistics, subprocess, tempfile, time, threading, math
P=argparse.ArgumentParser();P.add_argument('app',type=pathlib.Path);P.add_argument('--runs',type=int,default=3);P.add_argument('--out',type=pathlib.Path,required=True);A=P.parse_args();A.out=A.out.resolve();A.out.mkdir(mode=0o700,parents=True,exist_ok=True)
if A.runs < 1: P.error('--runs must be positive')
exe=A.app.resolve()/'Contents/MacOS/codex-pacer-desktop'
def clock(s):
 days=0
 if '-' in s: d,s=s.split('-',1); days=int(d)
 t=0
 for v in s.split(':'): t=t*60+float(v)
 return days*86400+t
def sample(pid):
 rows={}
 for line in subprocess.check_output(['/bin/ps','-ax','-o','pid=,ppid=,rss=,time='],text=True).splitlines():
  try: p,pp,r,t=line.split();rows[int(p)]=(int(pp),int(r),clock(t))
  except (ValueError,IndexError):pass
 if pid not in rows:return None
 desc={pid}
 while True:
  n=desc|{p for p,r in rows.items() if r[0] in desc}
  if n==desc:break
  desc=n
 return rows[pid][1],rows[pid][2],sum(rows[p][1] for p in desc),len(desc)
def stats(v):
 if not v:return None
 s=sorted(v);return {'median':round(statistics.median(s),3),'p95':round(s[max(0,math.ceil(.95*len(s))-1)],3),'max':round(max(s),3)}
summaries=[]
for mode in ('--ui-smoke','--background-smoke'):
 for i in range(1,A.runs+1):
  with tempfile.TemporaryDirectory(prefix='pacer-perf-',dir=A.out) as home:
   env=dict(os.environ,HOME=home,CFFIXED_USER_HOME=home,CODEX_HOME=home+'/.codex');start=time.monotonic(); logs=[]
   p=subprocess.Popen([str(exe),mode],cwd=home,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,bufsize=1)
   def read():
    for l in p.stdout:
     if re.search(r'fixture UI checkpoint \d+|pacer ui smoke:|background smoke|background.*check|Pacer WebView check timed out',l,re.I): logs.append((round(time.monotonic()-start,3),l.strip()))
   reader=threading.Thread(target=read,daemon=True);reader.start();samples=[]
   while p.poll() is None and time.monotonic()-start<65:
    a=sample(p.pid);now=time.monotonic()-start
    if a and a[0]>0:samples.append((now,*a))
    time.sleep(.20)
   if p.poll() is None:
    p.terminate()
    try:p.wait(timeout=3)
    except subprocess.TimeoutExpired:p.kill();p.wait(timeout=3)
   reader.join(timeout=1); elapsed=time.monotonic()-start
   with (A.out/f'{mode[2:]}-{i}.csv').open('w') as f:
    w=csv.writer(f);w.writerow(['elapsed_s','main_rss_kib','main_cpu_seconds','tree_rss_kib','tree_count']);w.writerows(samples)
   cpu=[100*(b[2]-a[2])/(b[0]-a[0]) for a,b in zip(samples,samples[1:]) if b[0]>a[0] and b[2]>=a[2]]
   expected = 'pacer ui smoke:' if mode == '--ui-smoke' else 'background smoke:'
   passed = p.returncode == 0 and bool(samples) and any(expected in line.lower() and line.rstrip().endswith('OK') for _,line in logs)
   result={'mode':mode,'run':i,'exit':p.returncode,'passed':passed,'elapsed_seconds':round(elapsed,3),'startup_checkpoint0_seconds':next((t for t,l in logs if 'checkpoint 0' in l),None),'samples':len(samples),'main_rss_MiB':stats([s[1]/1024 for s in samples]),'main_interval_cpu_percent_one_core':stats(cpu),'main_total_cpu_seconds_observed':max(s[2] for s in samples) if samples else None,'tree_max_count':max((s[4] for s in samples),default=0),'tree_rss_MiB':stats([s[3]/1024 for s in samples]),'markers':logs};summaries.append(result);print(json.dumps(result,ensure_ascii=False),flush=True)
   (A.out/'summary.json').write_text(json.dumps(summaries,indent=2,ensure_ascii=False))

# Aggregate pooled sample statistics across all runs.
for mode in ('ui-smoke','background-smoke'):
 rss=[];cpu=[];cpu_secs=[];complete=[];ready=[]
 for i in range(1,A.runs+1):
  rows=list(csv.DictReader((A.out/f'{mode}-{i}.csv').open()))
  tuples=[(float(x['elapsed_s']),int(x['main_rss_kib'])/1024,float(x['main_cpu_seconds'])) for x in rows]
  rss.extend(x[1] for x in tuples)
  if tuples:cpu_secs.append(max(x[2] for x in tuples))
  cpu.extend(100*(b[2]-a[2])/(b[0]-a[0]) for a,b in zip(tuples,tuples[1:]) if b[0]>a[0] and b[2]>=a[2])
 for run in summaries:
  if run['mode']!='--'+mode:continue
  if run['passed'] and run['markers']:complete.append(run['markers'][-1][0])
  if run['startup_checkpoint0_seconds'] is not None:ready.append(run['startup_checkpoint0_seconds'])
 print(json.dumps({'scenario':mode,'rss_samples':len(rss),'cpu_intervals':len(cpu),'main_rss_mib':stats(rss),'interval_cpu_one_core_pct':stats(cpu),'observed_cpu_s_per_run':stats(cpu_secs),'completion_s':stats(complete),'ui_checkpoint0_s':stats(ready)}),flush=True)
if any(not r['passed'] for r in summaries):raise SystemExit(1)
