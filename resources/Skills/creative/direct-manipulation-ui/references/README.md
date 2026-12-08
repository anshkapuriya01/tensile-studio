# Direct manipulation specs

Ten build specs, one per file. Every spec gives a complete single-file build:
- `index.html` with no build step and no framework
- an invented placeholder brand
- asset prompts
- the landmarks to measure in the generated images
- acceptance checks

These specs are Tensile Studio's own text.

## Running a build locally

```
mkdir demo && cd demo                 # the agent writes index.html here
mkdir assets                          # images from the spec's asset prompts
python3 -m http.server 8000
```

Open http://localhost:8000/. Use a local server rather than `file://`; browsers
block WebGL from reading images on file pages, so the canvas stays blank.

Add `?capture=1` to the URL to play the scripted demo. In the browser console:
- `window.__ready()` reports whether assets are loaded.
- `window.__seek(t)` draws the exact frame for `t` seconds, for frame-exact
  recording.
