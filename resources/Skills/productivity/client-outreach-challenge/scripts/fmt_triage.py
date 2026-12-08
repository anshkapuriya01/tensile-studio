"""Compact formatter for triage.py JSON lines (used by chk.sh)."""
import sys, json
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        d = json.loads(line)
    except Exception:
        print('RAW', line[:200]); continue
    if d.get('err'):
        print('ERR ', d.get('u'), d.get('err')); continue
    print(f"{d.get('st')} {d.get('u')} -> {d.get('final')}")
    print(f"   title={d.get('title','')[:70]!r} emails={d.get('emails')} credit={d.get('credit')} gen={d.get('gen')} flags={d.get('flags')}")
    print(f"   tail: {(d.get('tail') or '')[-150:]}")
