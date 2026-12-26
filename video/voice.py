"""Speaks the script with Kokoro, a local open-weights voice (Apache 2.0). Only needed when the words change:
the spoken lines are kept in video/voice/, so building the video doesn't need this.

Setup:  pip install kokoro-onnx soundfile, then download kokoro-v1.0.onnx and voices-v1.0.bin from
        https://github.com/thewh1teagle/kokoro-onnx/releases
Usage:  python video/voice.py kokoro-v1.0.onnx voices-v1.0.bin
"""
import json, pathlib, sys

import numpy as np
import soundfile
from kokoro_onnx import Kokoro

HERE = pathlib.Path(__file__).parent
kokoro = Kokoro(sys.argv[1], sys.argv[2])
only = sys.argv[3:]
for line in json.loads((HERE / "script.json").read_text()):
    if only and line["id"] not in only:
        continue
    audio, rate = kokoro.create(line.get("say", line["text"]), voice="bm_george", speed=line.get("speed", 1.0), lang="en-gb")
    loud = np.flatnonzero(np.abs(audio) > 0.01)
    audio = audio[max(loud[0] - rate // 50, 0) : loud[-1] + rate // 8]
    soundfile.write(HERE / "voice" / f"{line['id']}.flac", audio, rate)
    print(f"{line['id']:10} {len(audio) / rate:5.2f} s  {line['text']}")
