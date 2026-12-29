#!/usr/bin/env python3
import math
import wave
from array import array
from pathlib import Path

RATE = 22050
NOTES = [(0.0, 523.25), (0.18, 659.25)]
LENGTH = 0.9

target = Path(__file__).parent.parent / "src-tauri/plugins/rest-timer/android/src/main/res/raw/rest_over.wav"


def level(time):
    total = 0
    for start, pitch in NOTES:
        age = time - start
        if age > 0:
            total += math.sin(math.tau * pitch * age) * min(1, age / 0.02) * math.exp(-6 * age)
    return 0.3 * total * min(1, (LENGTH - time) / 0.05)


samples = array("h", (round(32767 * level(i / RATE)) for i in range(int(RATE * LENGTH))))
with wave.open(str(target), "wb") as sound:
    sound.setnchannels(1)
    sound.setsampwidth(2)
    sound.setframerate(RATE)
    sound.writeframes(samples.tobytes())
