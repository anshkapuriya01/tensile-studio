#!/bin/bash
# Headless phone-width screenshots when the automation browser's capture_screenshot() times out.
# Usage: bash phone_shots.sh name=URL [name=URL ...]
# Runs Playwright's chrome-headless-shell (390px wide, iPhone UA, 45s cap per site) in parallel,
# saves $HOME/.tensile/cache/scratch/shots/<name>.png and tiles them 4 per image
# (tile_<n>_<names>.png) so one vision_analyze call judges four sites.
# Not true mobile emulation (no device scale): responsive sites lay out at 390px, fixed-width
# desktop sites show cut off on the right. Good enough for "could it honestly look better?".
OUT=$HOME/.tensile/cache/scratch/shots
mkdir -p "$OUT"
HS=$(ls -d $HOME/Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-mac*/chrome-headless-shell 2>/dev/null | tail -1)
[ -z "$HS" ] && HS=$(find $HOME/Library/Caches/ms-playwright -name chrome-headless-shell -type f 2>/dev/null | tail -1)
[ -z "$HS" ] && { echo "no chrome-headless-shell found under ~/Library/Caches/ms-playwright"; exit 1; }
UA="Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1"
shot() {
  rm -f "$OUT/$1.png"
  perl -e 'alarm shift; exec @ARGV' 45 "$HS" --headless --disable-gpu --hide-scrollbars --user-agent="$UA" \
    --window-size=390,1700 --virtual-time-budget=6000 --screenshot="$OUT/$1.png" "$2" >/dev/null 2>&1
}
for pair in "$@"; do shot "${pair%%=*}" "${pair#*=}" & done
wait
names=()
for pair in "$@"; do n=${pair%%=*}; [ -f "$OUT/$n.png" ] && names+=("$n") || echo "FAILED $n"; done
i=0; g=0
while [ $i -lt ${#names[@]} ]; do
  grp=("${names[@]:$i:4}"); args=(); fc=""; k=0
  for n in "${grp[@]}"; do args+=(-i "$OUT/$n.png"); fc="$fc[$k]scale=390:-1,crop=390:1500:0:0,pad=400:1500:0:0:white[v$k];"; k=$((k+1)); done
  ins=""; for ((j=0;j<k;j++)); do ins="$ins[v$j]"; done
  if [ $k -gt 1 ]; then fc="$fc${ins}hstack=$k"; else fc="${fc%;}"; fc="${fc%\[v0\]}"; fi
  out="$OUT/tile_${g}_$(IFS=_; echo "${grp[*]}").png"
  ffmpeg -y -loglevel error "${args[@]}" -filter_complex "$fc" "$out" && echo "TILE $out"
  i=$((i+4)); g=$((g+1))
done
