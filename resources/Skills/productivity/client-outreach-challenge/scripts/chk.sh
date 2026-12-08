#!/bin/bash
# Bulk first pass: leads.py check on every URL, then triage.py (75s hard deadline) on the new ones,
# printed compactly. Usage: bash chk.sh URL [URL ...]   (keeps each terminal call well under the
# ~7 min that kills a cron session)
S=$(cd "$(dirname "$0")" && pwd)
ok=()
for u in "$@"; do
  r=$(python3 "$S/leads.py" check "$u" 2>&1 | head -3 | tr '\n' ' ')
  case "$r" in
    *DUPLICATE*|*SKIPPED*|*DNC*|*skipped*) echo "DUP  $u :: ${r:0:100}";;
    *) ok+=("$u");;
  esac
done
echo "---- triage (${#ok[@]}) ----"
[ ${#ok[@]} -gt 0 ] && TRIAGE_DEADLINE=75 python3 "$S/triage.py" "${ok[@]}" 2>&1 | python3 "$S/fmt_triage.py"
