#!/bin/bash
# Send a batch of verified first emails with all gates in one go.
# usage: bash send_batch.sh rows.tsv us|eu
# TSV columns (tab separated, NO empty fields: use "-" for no contact name):
#   business  email  website  country  niche  city  contact  issues(a|b|c)  subject  body_file
# body_file is absolute or relative to $HOME/.tensile/cache/scratch.
# Gates per row: quota remaining > 0, 35-50 words before the signature, no '>' in the
# body, leads.py check == NEW. Then add -> send -> sent (or set send_failed).
# bash `read` with IFS=tab collapses empty fields, hence the "-" placeholder.
export PATH="$HOME/.local/bin:$PATH"
S=$HOME/.tensile/skills/productivity/client-outreach-challenge/scripts
GW=$HOME/.tensile/skills/productivity/google-workspace/scripts
D=$HOME/.tensile/cache/scratch
L="python3 $S/leads.py"
REGION="${2:-us}"
while IFS=$'\t' read -r biz to web country niche city contact issues subj f; do
  [ -z "$biz" ] && continue
  [ "$contact" = "-" ] && contact=""
  REM=$($L quota | jq -r '.remaining')
  if [ "$REM" -le 0 ]; then echo "QUOTA FULL, stop"; break; fi
  case "$f" in /*) F="$f";; *) F="$D/$f";; esac
  W=$(sed '/^Ansh Kapuriya$/,$d' "$F" | wc -w | tr -d ' ')
  G=$(grep -c '>' "$F")
  if [ "$W" -gt 50 ] || [ "$W" -lt 35 ] || [ "$G" -ne 0 ]; then echo "$biz GATE FAIL words=$W gt=$G"; continue; fi
  CHK=$($L check "$web" --email "$to" 2>&1 | head -1)
  case "$CHK" in NEW*) ;; *) echo "$biz CHECK: $CHK"; continue;; esac
  ADD=$($L add --business "$biz" --email "$to" --website "$web" --country "$country" --region "$REGION" --niche "$niche" --city "$city" --contact-name "$contact" --issues "$issues" 2>&1)
  ID=$(echo "$ADD" | grep -oE 'L[0-9]{3,}' | head -1)
  if [ -z "$ID" ]; then echo "$biz ADD FAILED: $ADD"; continue; fi
  OUT=$(sh $GW/tensile_run.sh $S/mailer.py send --to "$to" --subject "$subj" --body-file "$F" 2>&1)
  MID=$(echo "$OUT" | jq -r '.id // empty' 2>/dev/null); TID=$(echo "$OUT" | jq -r '.threadId // empty' 2>/dev/null)
  if [ -n "$MID" ]; then
    $L sent "$ID" --stage initial --message-id "$MID" --thread-id "$TID" --subject "$subj"
    echo "SENT $ID | $biz | $to | words=$W | $subj | $MID"
  else
    $L set "$ID" status=send_failed notes="$(echo "$OUT" | tr '\n' ' ' | cut -c1-200)"
    echo "$ID $biz SEND FAILED: $OUT"
  fi
  sleep 3
done < "$1"
$L quota
