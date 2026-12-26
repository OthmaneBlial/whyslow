# The launch video

Everything in the video is made by the code in this folder: picture, music, sound effects and voice. Rebuild it with one command, from the top of the repository:

```sh
node video/build.mjs
```

It takes about four minutes and writes to `docs/media/`:

| File | What it is |
| --- | --- |
| `whyslow-launch.mp4` | The launch video, 1920x1080, 58 seconds, with sound |
| `whyslow-launch-vertical.mp4` | The same film for phones, 1080x1920 |
| `whyslow-demo.gif`, `whyslow-demo.webm` | A 15 second loop for the README and the website |

Add `wide`, `tall` or `loop` to build only one of them. The still pictures (poster, social image, icons) come from `scripts/build-images.mjs`.

**You need** Node 22 or newer, Chrome (or Chromium, set `CHROME=/path/to/it` if it isn't found) and ffmpeg. There are no npm packages.

## How it works

- `timeline.mjs` says when everything happens. Picture and sound both read it.
- `page/` is a web page with one function, `render(seconds)`, that draws any moment of the film. `build.mjs` steps through it in headless Chrome and hands the frames to ffmpeg.
- `captures/` holds what `whyslow --demo` printed in a real terminal, colours included. The video only shows that text. After changing the output of whyslow, record it again: `cargo build --release && python3 video/capture.py target/release/whyslow`
- `audio.mjs` composes the soundtrack from sine waves and noise, so there is nothing to license. The music is one tune, played at half speed until the fixes speed it up. The mix is set to -16 LUFS.
- `voice/` holds the spoken lines, made with [Kokoro](https://github.com/thewh1teagle/kokoro-onnx), a text-to-speech model with open weights that runs on your own computer. `voice.py` explains how to make them again after changing `script.json`.

To look at single frames while working on it: `node video/frame.mjs wide some-folder 1.5 12 33.4`

## Use your own voice

Record each line of [voiceover.txt](../docs/media/voiceover.txt), save it as `voice/<id>.flac` and build again. The ids are in `script.json`.
