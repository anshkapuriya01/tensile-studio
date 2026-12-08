#!/bin/bash
# Cron pre-run gate for the outreach inbox watcher (client-outreach-challenge skill).
# Wakes the agent only when a watched lead thread has a new, unprocessed inbound message;
# otherwise prints {"wakeAgent": false} so the tick costs no LLM call and sends nothing.
# Runs every 30 min, so a one-off network/DNS blip is retried and then ignored: Ansh is
# only alerted after 3 failed ticks in a row (about 90 minutes), then at most every 6 hours
# (every 12th failed tick) while the outage lasts, so the chat isn't flooded.
export PATH="$HOME/.local/bin:$PATH"
GW="$HOME/.tensile/skills/productivity/google-workspace/scripts"
S="$HOME/.tensile/skills/productivity/client-outreach-challenge/scripts"
FAILS="$HOME/.tensile/outreach/gate_failures"
ALERT_AFTER=3
REALERT_EVERY=12

check() { sh "$GW/tensile_run.sh" "$S/mailer.py" new-replies --days 3 2>&1; }

fail() {  # $1 = reason, $2 = output
  n=$(( $(cat "$FAILS" 2>/dev/null || echo 0) + 1 ))
  echo "$n" > "$FAILS"
  if [ "$n" -ge "$ALERT_AFTER" ] && [ $(( (n - ALERT_AFTER) % REALERT_EVERY )) -eq 0 ]; then
    echo "Inbox gate has failed $n checks in a row ($1):"; echo "$2" | tail -5; exit 1
  fi
  echo '{"wakeAgent": false}'; exit 0
}

OUT=$(check) || { sleep 20; OUT=$(check) || fail "Gmail check error" "$OUT"; }
COUNT=$(printf '%s' "$OUT" | python3 -c 'import json,sys; print(len(json.load(sys.stdin)))' 2>/dev/null) \
  || fail "unreadable output" "$OUT"
echo 0 > "$FAILS"
if [ "$COUNT" = "0" ]; then
  echo '{"wakeAgent": false}'
else
  echo "NEW INBOUND MESSAGES IN LEAD THREADS ($COUNT):"
  echo "$OUT"
  echo '{"wakeAgent": true}'
fi
