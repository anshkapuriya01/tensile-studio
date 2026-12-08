#!/bin/bash
# Cron no-agent job (every 5 min): send at most ONE queued outreach email.
# Logic lives in the client-outreach-challenge skill: scripts/outreach_queue.py tick.
# Prints nothing unless sending is broken (the queue script throttles its own alerts).
# A crash of the script itself is reported on the 2nd crash in a row, then every 6 hours,
# and always exits 0 so the scheduler doesn't post a raw failure every 5 minutes.
export PATH="$HOME/.local/bin:/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:$PATH"
Q="$HOME/.tensile/skills/productivity/client-outreach-challenge/scripts/outreach_queue.py"
CRASHES="$HOME/.tensile/outreach/sender_crashes"
OUT=$(python3 "$Q" tick 2>&1)
RC=$?
if [ $RC -eq 0 ]; then
  echo 0 > "$CRASHES"
  [ -n "$OUT" ] && printf '%s\n' "$OUT"
  exit 0
fi
n=$(( $(cat "$CRASHES" 2>/dev/null || echo 0) + 1 ))
echo "$n" > "$CRASHES"
if [ "$n" -eq 2 ] || { [ "$n" -gt 2 ] && [ $(( (n - 2) % 72 )) -eq 0 ]; }; then
  echo "⚠️ Outreach sender crashed $n times in a row, so no emails are going out. Open Tensile and say \"fix the outreach sender\"."
  printf '%s\n' "$OUT" | tail -3
fi
exit 0
