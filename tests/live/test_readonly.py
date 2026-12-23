import importlib.util,json,pathlib,unittest
path=pathlib.Path(__file__).resolve().parents[2]/'scripts/verify-live-readonly.py'
s=importlib.util.spec_from_file_location('live',path);live=importlib.util.module_from_spec(s);s.loader.exec_module(live)
def q():
 return {'accountId':'fixture-acct','rateLimitsByLimitId':{'codex':{'limitId':'codex','primary':{'windowDurationMins':300,'usedPercent':50.5,'resetsAt':150},'secondary':{'windowDurationMins':10080,'usedPercent':21,'resetsAt':200}}}}
class RPC:
 def __init__(self,_):self.calls=[]
 def __enter__(self):return self
 def __exit__(self,*_):pass
 def initialize(self):pass
 def read(self,m,p):
  if m not in live.AccountOnly.methods:raise AssertionError()
  self.calls.append(m)
  if m=='account/read':
   assert p=={'refreshToken':False};return {'userId':'fixture-person','account':{'type':'chatgpt'}}
  assert m=='account/rateLimits/read';return q()
class TestLive(unittest.TestCase):
 def test_no_desktop_no_sidecar(self):
  def fail(_):raise AssertionError()
  self.assertFalse(live.run(lambda:None,fail)['canSend'])
 def test_detached_success_never_binds_or_sends_and_redacts(self):
  o=live.run(lambda:{'version':'sample'},RPC,lambda:100)
  self.assertEqual('detached_sample_ok',o['status']);self.assertFalse(o['canSend']);self.assertFalse(o['resetObserved']);self.assertEqual('not_proven',o['desktopAccountBinding'])
  self.assertNotIn('fixture-',json.dumps(o));self.assertEqual(o['windows'][300]['remainingPercent'],49.5)
 def test_desktop_change_suppresses_window_snapshot(self):
  it=iter([{'version':'one'},{'version':'two'}]);o=live.run(lambda:next(it),RPC,lambda:100)
  self.assertNotIn('windows',o);self.assertFalse(o['canSend'])
 def test_reject_invalid_and_past_samples(self):
  for k,b in [('usedPercent',-1),('usedPercent',101),('usedPercent',True),('resetsAt',100),('windowDurationMins',10080)]:
   z=q();z['rateLimitsByLimitId']['codex']['primary'][k]=b;self.assertIsNone(live.normalized(z,100))
 def test_read_methods_exclude_all_threads(self):
  self.assertEqual(live.AccountOnly.methods,{'initialize','account/read','account/rateLimits/read'})
 def test_account_switch_suppresses_window_snapshot(self):
  class Change(RPC):
   def read(self,m,p):
    result=super().read(m,p)
    if m=='account/rateLimits/read' and len(self.calls)>2:result['accountId']='different'
    return result
  o=live.run(lambda:{'version':'test'},Change,lambda:100);self.assertNotIn('windows',o);self.assertFalse(o['canSend'])
