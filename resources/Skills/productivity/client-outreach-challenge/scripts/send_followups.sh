#!/bin/bash
# Send a batch of follow-ups (fu1/fu2) with gates.
# usage: bash send_followups.sh rows.tsv
# TSV columns (tab separated): lead_id  stage(fu1|fu2)  initial_message_id  email  body_file
# body_file is absolute or relative to $HOME/.tensile/cache/scratch.
# Gates: 25-50 words (incl. the 'Ansh' sign-off) and no '>' in the body.
export PATH="$HOME/.local/bin:$PATH"
S=$HOME/.tensile/skills/productivity/client-outreach-challenge/scripts
GW=$HOME/.tensile/skills/productivity/google-workspace/scripts
D=$HOME/.tensile/cache/scratch
# Gate: send only rows whose (lead_id, stage) is due right now (skips replied, dropped, too-soon leads).
DUE=$( { python3 $S/leads.py due --region us; python3 $S/leads.py due --region eu; } | jq -r '.[] | "\(.id) \(.stage)"' )
while IFS=$'\t' read -r id stage sid to f; do
  [ -z "$id" ] && continue
  if ! printf '%s\n' "$DUE" | grep -qx "$id $stage"; then echo "$id $stage SKIP not due now"; continue; fi
  case "$f" in /*) F="$f";; *) F="$D/$f";; esac
  W=$(wc -w < "$F" | tr -d ' '); G=$(grep -c '>' "$F")
  if [ "$W" -gt 50 ] || [ "$W" -lt 25 ] || [ "$G" -ne 0 ]; then echo "$id SKIP words=$W gt=$G"; continue; fi
  OUT=$(sh $GW/tensile_run.sh $S/mailer.py followup --sent-id "$sid" --to "$to" --body-file "$F" 2>&1)
  MID=$(echo "$OUT" | jq -r '.id // empty' 2>/dev/null); TID=$(echo "$OUT" | jq -r '.threadId // empty' 2>/dev/null)
  if [ -n "$MID" ]; then
    python3 $S/leads.py sent "$id" --stage "$stage" --message-id "$MID" --thread-id "$TID"
    echo "$id $stage OK $MID"
  else
    echo "$id $stage FAILED: $OUT"
  fi
  sleep 2
done < "$1"
