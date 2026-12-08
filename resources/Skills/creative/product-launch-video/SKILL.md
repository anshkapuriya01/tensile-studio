---
name: product-launch-video
description: "Use when making a product launch or promo video."
version: 1.0.0
author: Tensile
license: MIT
metadata:
  tensile:
    tags: [video, launch, promo, b-roll, voiceover, elevenlabs, ffmpeg, playwright]
    related_skills: [humanizer, sales-fundamentals, animate]
---

# Product launch video (reference-driven, HTML-rendered)

## When to Use

- The user wants a launch, promo, teaser or explainer video for a product or site.
- The user hands you a reference video to model the new one on.
- The work involves B-roll, a voiceover, music or SFX.

Use this to make a launch or promo film for one of Ansh's products. Study a reference video,
write a short voiceover script, source real B-roll, rebuild the product UI as code-rendered
scenes, mix music, voice and SFX, then render to MP4.

Known-good implementations to copy and adapt rather than starting from scratch:
- `~/launch-video-2/`: the 2-min long-form version. It has whip/zoom transitions, global flash/shake/punch timelines, floating PNG objects, a site-style HUD, `script.json`-driven `tools/vo.py`, a `tools/build_timeline.py` that snaps the reveal to the beat and chains two music tracks, and `tools/gen_images.py`.
- `~/launch-video/`: the 44 s version (scenes/cs/).
- `~/launchvideo/`: an older variant. `tools/analyze_audio.py` lives here.

After copying `tools/` from an older project, `grep -n launch-video tools/*` and repoint every hard-coded `ROOT`/path (mix.py, extract_broll.py, cand_sheets.py, preview.sh, qa_sheets.py, mixkit_scrape.py). An un-repointed copy silently reads and overwrites the old project's outputs.

When the user asks for the "ElevenLabs MCP" and none is connected, call the ElevenLabs REST API through `tools/el.py`/`tools/vo.py` and say so in the report.

## Standing requirements (apply every time)

- **No AI slop.**
  - No AI-generated footage. Use AI imagery only when the user explicitly allows it, and only up to the count they give. Then generate isolated 3D objects as transparent PNGs (see `references/generated-graphics.md`) and use them as floating motion-graphic props, never as backgrounds or fake screenshots.
  - No cosmic, galaxy, atom or glowing-brain montages.
  - No hooded hackers, matrix or binary rain, holograms or cyborgs.
  - No lens-flare or particle spam, and no cheesy staged stock acting.
  - If the reference contains a section like this, replace it rather than copy it.
- **Take the theme from the product's own site.**
  - Load the site's real CSS, fonts, logo and icon sprite from the local repo (e.g. `~/code-search/public`) into the scenes.
  - Reuse its components: windows, chips, buttons, tickets, results tables.
  - Grade all B-roll toward the site's palette.
- **Every on-screen or spoken claim must be true and checked.**
  - Verify result counts, star counts and repo names against live sources (e.g. the GitHub API) or the site's recorded demo data.
  - Never invent output from third-party tools, such as CLI responses or empty-state copy. Show only what you can verify, or use a neutral depiction.
- **No copyrighted film or meme clips**, even when the reference uses them. Use free-licence stock (Mixkit) instead.
- **VO copy goes through the humanizer skill.** Write short spoken sentences with specific true details and no marketing clichés. A brand headline taken from the site may stay as it is.

## Procedure

1. **Get the reference readable.** Copy it out of `~/Downloads` into the project.
   - If macOS blocks Downloads ("Operation not permitted"), the permission prompt never reappears once denied.
   - Open `x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders` and ask the user to enable Downloads access, or to drag the file into `~`.
2. **Analyse the visuals with vision subagents.** You can't view images yourself.
   - Extract frames with `ffmpeg -vf fps=2,scale=960:-2`.
   - Tile them into labelled contact sheets with PIL: 3x2 tiles with a yellow `t=` label. Homebrew ffmpeg may lack `drawtext`.
   - Detect scene cuts with `select='gt(scene,0.2)',showinfo` and `-v info`. With `-v error` it prints nothing.
   - Delegate about 8 sheets per child, always passed via `images`. A child without them is blind.
   - Ask for a per-shot table: type, content, on-screen text and font, transition, relation to VO.
   - Also ask for a summary: B-roll use, palette, typography, pacing and motion.
3. **Analyse the reference audio.**
   - Run ElevenLabs Scribe with word timestamps, diarize and audio-event tags. This gives the script, its pacing and the music-only gaps.
   - Run `~/launchvideo/tools/analyze_audio.py` for BPM, beat grid and drop time.
   - Run `~/launch-video/tools/pitch.py` for voice F0 (about 110 Hz means male) and words per second.
4. **Write the script.**
   - Mirror the reference's arc: a relatable problem told as a mini-story in UI, then a reaction or humour beat.
   - Then "Introducing X" on a full-bleed brand-colour card.
   - Then 2-3 product beats and a music-only montage.
   - End on a brand line and an end card with the URL.
   - Aim for about 11 lines and about 25 s of speech in a 44 s film.
   - For a film of 2 min or more: write about 29 lines (about 135 s of speech at speed 1.08). Open with a music-only cold open of 16 beats: strobe B-roll on every beat with Anton slam words, then a beat of black. Follow the site's own section order (old way, no setup, how it works, limits, agents, use cases, pricing). Give every feature beat one true detail from the site or README. Show use cases with the site's recorded demo searches and their real top results.
   - Write the TTS text for a pronunciation, e.g. "amplified" for amplfyd. Put the real spelling only on screen, and override that caption token, because Scribe returns its own spelling.
5. **Record the voiceover.**
   - `tools/vo.py` generates one line per call, passing `previous_text`/`next_text`, then runs Scribe on each line and compares it to the script.
   - Regenerate any line that fails. A trailing extra word ("...exists and") comes from the `next_text` continuation.
   - Then `tools/build_timeline.py` writes one timeline.json with VO placements, absolute word times and the music beat grid. The scene and the mixer both read it.
6. **Source the B-roll.**
   - Write a shot list, with each shot tied to a VO line.
   - Scrape Mixkit tag pages with `tools/mixkit_scrape.py` and shortlist about 45 clips by title.
   - Pull 360p previews and 3-frame strips with `tools/preview.sh` and `tools/cand_sheets.py`.
   - A vision child picks a best and a backup per need, with in-point, lighting and caption space, plus a reject list.
   - Cut exact shot lengths, grade them and export JPEG sequences with `tools/extract_broll.py` (plan.json in, frames/ and manifest.json out).
   - Hold each shot 0.6-1.5 s, up to 3 s for a shot that carries a line, as in the reference.
   - Cut each clip with its on-screen length plus about 0.3 s, so that the outgoing tail of a whip transition still has frames.
   - If the only fitting clip is vertical but shot on black (e.g. an hourglass), give the plan entry `"fit": "pad"` (scale to 1080 high, pillarbox on black) rather than a heavy centre crop.
   - Expect the vision child to flag gaps. Plan a fallback for each need: reuse a spare section of a clip already used, or drop the shot.
7. **Build the scenes.**
   - Use one `index.html` + `scene.js`. Each shot is a DOM layer, and every frame is a pure function of t.
   - `renderFrame(t)` is async and awaits `img.decode()` for B-roll frames.
   - Build captions from the VO word timestamps, revealed word by word, with one accent-coloured payoff word.
   - Assert that the caption word count equals the VO word count.
   - Snap montage cuts to the beat grid.
   - Render stills with `node render.mjs scenes/x/index.html --stills a,b,c`.
8. **QA stills before the full render.**
   - Make 2x2 labelled sheets with `tools/qa_sheets.py`.
   - Give them to a strict art-direction vision child along with the intended content per timestamp.
   - Ask for overlaps, cut-off text, scale problems and slop, each with a fix and a P0/P1/P2 severity. The report goes to `out/qa/reportN.md`.
   - Plan for about 3 rounds.
   - From round 2 on, point the child at the previous report and list what changed. Fixes often cause regressions, e.g. an overlay that leaks onto other shots.
   - Also list deliberate choices (site-faithful strings, 720p stock) so they aren't re-flagged.
   - Include stills mid-transition, not only mid-shot.
   - Before writing scene code, read `references/scene-engine.md`. It records the defect classes QA kept catching and the rule for each.
   - A full draft render (about 4 min for 44 s at 1080p30) can run in the background while a QA round runs.
9. **Mix** with `tools/mix.py`.
   - Normalise each VO line to the same RMS.
   - Set the music fader keyframes from measured per-section RMS.
   - Duck the music under VO by about 4.5 dB (60 ms attack, 350 ms release).
   - Add a hard music dip on the punchline beat, and a riser into the drop, aligned to the reveal.
   - Place SFX at -4 to -22 dB.
   - Finish with two-pass loudnorm to -14 LUFS / -1 dBTP.
   - Verify by running Scribe on the final mix: every line must transcribe correctly at its planned time. Compare each line's words inside a ±0.3 s window. A mismatch that is only a neighbouring line's first or last word, or a numeral or spelling variant, is fine.
   - Derive every SFX time from the same timeline word times and shot boundaries the scene uses: whooshes at each whip start, kicks or stamps on slam words, typing under typed text, a riser and reverse cymbal ending on the reveal. Keep the list of whip start times in the mixer in sync with the scene.
10. **Render** with `node render.mjs scenes/x/index.html --audio out/mix.wav --out out/<name>.mp4` (30 fps). Spot-check frames of the final MP4 with a vision child before reporting.

## Pitfalls

- **When the user demands the "most popular" music or SFX, source them from ranked listings and say which rank was used.** Use Mixkit `?sort=popular` for music and Freesound sorted by downloads with a CC0 filter for SFX (recipes in `references/stock-footage.md`). Never synthesise SFX when the user forbids it.
- **Pick music by measurement, not by ear.** You can't hear it.
  - Profile candidates with `tools/profile_music.py`: per-4 s RMS, low and high band, onset density.
  - Choose a sparse intro with a clear drop, and set the track offset so the drop lands on the "Introducing" card.
  - Tell the user which track you chose and that it was picked by analysis.
  - Popular energetic Mixkit tracks are mostly under 2 min. For a longer film, chain two tracks with the same BPM, measured with `analyze_audio.py` (e.g. 706 "Games Music" and 157 "Infected Vibes", both 140 bpm). Cut on a bar line before the first track ends. Pick the second track's entry offset so that its natural ending lands on the end card.
  - Compute the music offset from the drop's beat (`first_beat + drop_beat_index*period`), not from the raw drop time, so that every beat lines up with the video grid.
- **Keep one timeline file.** Hard-coding VO times in both the scene and the mixer lets the captions drift out of sync.
- **Check what real data will show on screen.** Real repo or user names can be off-brand. Look at the rows before writing a VO line that points at one ("twelve stars"), and pick a row you can show.
- **Background work only reports back between turns.** After starting a long render or a child task, end the turn.

Details:
- `references/audio-and-voice.md`: ElevenLabs limits, voice IDs, mix recipe.
- `references/stock-footage.md`: Mixkit URL patterns, licences, grading, clip clichés to avoid.
- `references/scene-engine.md`: frame loop, captions, layout and transition rules for the HTML scenes.
- `references/generated-graphics.md`: how to make the transparent PNG props with the OpenAI Image API (only when the user allows them).
