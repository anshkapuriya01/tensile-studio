# Audio and voice

## ElevenLabs (key is `ELEVENLABS_API_KEY` in ~/.tensile/.env)

- Ansh's key is scoped: `/v1/user` and `/v1/voices` return missing_permissions. Use premade voice IDs directly:
  - Brian `nPczCjzI2devNBz1zQrb`: deep, calm US narrator. This one worked well.
  - Adam `pNInz6obpgDQGcFmaJgB`
  - Daniel `onwK4e9ZLuTAKqWW03F9`
  - George `JBFqnCBsd6RMkjVDRZzb`
- TTS settings: `eleven_multilingual_v2`, stability 0.45, similarity 0.8, style 0.25, speed 1.0.
- Use output format `mp3_44100_128`. The 192 kbps format needs the Creator tier.
- The Music API (`/v1/music`) needs a paid plan, so source music elsewhere.
- Sound generation (`/v1/sound-generation`) works:
  - `duration_seconds` must be between 0.5 and 30. For very short UI pops and ticks, use Mixkit SFX instead.
  - End each prompt with "no music, no voice".
  - Scribe can sanity-check the result: it tags things like `[typing]` and `[whooshing sound]`.
- Free-tier TTS output has no commercial licence. Mention this when you deliver a launch video for commercial use.
- Scribe STT is a multipart POST to `/v1/speech-to-text` with model `scribe_v1` and `timestamps_granularity=word`. It writes numbers as numerals ("12"), so normalise before comparing with the script.

## Mix recipe (tools/mix.py)

- Decode everything with ffmpeg to 48 kHz stereo float32 and sum the tracks in numpy.
- First measure the music RMS per section at the chosen offset.
- Target levels:
  - VO lines: -19.5 dBFS RMS.
  - Music under VO, before ducking: about -26 dBFS RMS.
  - Music in the music-only break: about -20 dBFS RMS.
  - Fade the music out over the last 3-4 s.
  - For an "energetic" brief, run hotter: VO -18.5, music under VO about -23, music-only sections about -16.5, duck 5 dB (50 ms attack, 300 ms release). Keep the hard dips: one on the punchline ("Zero results"), and a pull of -10 to -16 dB into the reveal that snaps back on the drop.
- When chaining two tracks, decode each with its own offset, crossfade about 0.12 s on the bar line, and match the second track's RMS to the first's over 8 s on either side of the switch before the fader runs.
- For an energetic film, set TTS speed to about 1.08 and style to about 0.45 (stability 0.40).
- Duck the music with an envelope follower on the VO bus. -4.5 dB keeps the bed audible.
- Write vo, music and fx stems next to the mix so a level problem can be traced to its source.
- Run two-pass loudnorm (I=-14, TP=-1, linear=true), then confirm with `ebur128=peak=true`.
