# Stock footage and music sources

## Mixkit (free licence, commercial use, no attribution, no API key)

- Listing pages are `https://mixkit.co/free-stock-video/<tag>/` and `?page=2`.
  - Clip links look like `/free-stock-video/<slug>-<id>/`.
  - Fetch with a browser User-Agent.
- Video files are at `https://assets.mixkit.co/videos/<id>/<id>-1080.mp4`.
  - `-720.mp4` and `-360.mp4` also exist. 4K returns 403.
  - Some clips have no public 1080 file. You then get about 111 bytes of AccessDenied XML, with HTTP 200 on a ranged GET.
  - So check the file size and fall back to 720.
  - Newer clips (IDs around 100000 and up) can have no public file at any resolution under this pattern. Drop them from the shortlist rather than debugging.
- Ranked music: `https://mixkit.co/free-stock-music/mood/energetic/?sort=popular` (also on genre pages).
  - In each `item-grid__item` chunk, the title is the first `title[^>]*>\s*([A-Z][^<]+)<` match. Genre and mood tags are the `/free-stock-music/...` hrefs.
  - The page gives a rank but no counts, so report the rank.
- Music lives on tag and mood pages, e.g. `/free-stock-music/tag/technology/` or `/free-stock-music/mood/propulsive/`.
  - Parse `data-audio-player-item-id-value` in each `item-grid__item`.
  - Full tracks are at `https://assets.mixkit.co/music/<id>/<id>.mp3`.
- SFX previews are at `https://assets.mixkit.co/active_storage/sfx/<id>/<id>-preview.mp3`. Vetted ones are in `~/launchvideo/audio/sfx*`.
- Pexels and Pixabay listing pages sit behind a Cloudflare challenge in the automated browser. A Pixabay page fetched through `web_extract` loads, but it shows no popularity counts. Mixkit and Freesound work without a key.

## Freesound SFX (popular, CC0)

- Ranked search: `https://freesound.org/search/?q=<q>&s=Downloads+(most+first)&f=license:%22Creative+Commons+0%22`. A plain urllib GET with a browser User-Agent works.
- Each `class="bw-player"` block carries `data-sound-id`, `data-title`, `data-duration` and `data-mp3`. Swap `-lq.mp3` for `-hq.mp3` to get the 128 kbps preview, which needs no login.
- Record the id, title, URL `https://freesound.org/s/<id>/` and licence in `audio/sfx/fs/picked.json` for the credits.
- Proven top-downloaded CC0 picks:
  - whoosh 60013, swipe 60007, swoosh 169867
  - Cinematic Impact 177242, Dramatic Hit 222517
  - riser 685256, reverse crash 110218
  - Keyboard Typing 331656, Mouse click sounds 347544
  - Pop 202230, Buzzer/error 493163, Stamp 362624
  - Bass Drop Huge 231660, Hard_Subby_Kick 102130
- Many files carry silence or several hits. Measure each file's onset and peak with an RMS envelope before placing it, so the hit lands on the frame.

## Picking clips

- Search by shot need, for example:
  - night developer
  - hands typing
  - confused reaction
  - a metaphor from the site's own copy, such as a haystack
  - relief
  - a hand along book spines
  - coffee
- Prefer the same actor and set across adjacent shots. Mixkit has series like this, e.g. 41645-41653.
- Reject:
  - vertical 9:16 clips
  - eye contact with the camera
  - visible text or logos
  - green "hacker" code
  - CGI-looking renders
- QA also flags these stock clichés as slop. Prefer natural desk-lit moments instead:
  - a hands-on-temples reaction against a black studio background
  - a desk stretch with eyes shut, which reads as tired, not relieved
  - a coffee cup beside legible, irrelevant code
  - a back-view arms-up "victory" at a skyline
- Keep the dark act's footage all at night. A sunny daylight shot breaks the act, so night-grade it or drop it.
- A literal metaphor (hay bales) can read as just "farm" unless the caption makes the link.

## Grading (ffmpeg, in extract_broll.py)

- Dark act ("night"):
  - `eq=contrast=1.10:brightness=-0.035:saturation=0.70:gamma=0.94`
  - then `colorbalance` to warm the mids and highlights and pull the blue down
  - then a slight crush with curves
- Light act ("warm"): mild contrast, saturation 0.86, and a gentle warm balance.
- Add light grain in the scene, on B-roll only; it hides 720p upscales. Add the vignette in CSS.
