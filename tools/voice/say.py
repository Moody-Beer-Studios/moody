"""Whole commands and sentences by computer voices: python say.py K N writes N phrases to
phrases/ and phrases/listK.txt (file, held out or not, words). Needs sherpa-onnx 1.12.40 and
Piper's voices under tts/ (README.md). A few speakers of each are held out to measure with."""

import os
import random
import sys

import sherpa_onnx
import soundfile as sf

SINGLE = (
    "stop,pause,play,record,again,redo,undo,another take,next track,previous track,keep it,go back,take it back,"
    "no range,loop,listen,next one,drop it"
).split(",")
ONES = (
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen "
    "eighteen nineteen"
).split()
TENS = "_ _ twenty thirty forty fifty sixty seventy eighty ninety".split()
# Not the L2-ARCTIC voice: what it was made from is not for commercial use.
VOICES = [("en_US-libritts_r-medium", 0.7, 40), ("en_GB-vctk-medium", 0.2, 8), ("en_US-arctic-medium", 0.1, 2)]

k, count = int(sys.argv[1]), int(sys.argv[2])
r = random.Random(100 + k)
sentences = open(os.path.join(os.path.dirname(__file__), "sentences.txt")).read().split("\n")[:-1]


def number(n):
    if n < 20:
        return ONES[n]
    if n < 100:
        return TENS[n // 10] + (" " + ONES[n % 10] if n % 10 else "")
    return ONES[n // 100] + " hundred" + (" " + number(n % 100) if n % 100 else "")


def phrase():
    q = r.random()
    if q < 0.5:
        return ("moody " if r.random() < 0.25 else "") + r.choice(SINGLE)
    if q < 0.72:
        a = r.choice([r.randrange(1, 40), r.randrange(1, 220)])
        b = a + r.choice([1, 2, 4, 8, 16, r.randrange(1, 60)])
        first = r.choice(["from", "from", "range", "from bar", "range from", "bar", "bars"])
        moody = "moody " if r.random() < 0.15 else ""
        return f"{moody}{first} {number(a)} to {r.choice(['', '', '', 'bar '])}{number(b)}"
    return "moody" if q < 0.76 else r.choice(sentences)


os.makedirs("phrases", exist_ok=True)
with open(f"phrases/list{k}.txt", "w") as out:
    n = 0
    for voice, share, held_out in VOICES:
        folder = f"tts/vits-piper-{voice}/"
        vits = sherpa_onnx.OfflineTtsVitsModelConfig(
            model=folder + voice + ".onnx", tokens=folder + "tokens.txt", data_dir=folder + "espeak-ng-data"
        )
        tts = sherpa_onnx.OfflineTts(sherpa_onnx.OfflineTtsConfig(sherpa_onnx.OfflineTtsModelConfig(vits=vits, num_threads=1)))
        held = set(random.Random(1).sample(range(tts.num_speakers), held_out))
        for test in (False, True):
            speakers = [s for s in range(tts.num_speakers) if (s in held) == test]
            for _ in range(int(count * share * (0.07 if test else 1))):
                words = phrase()
                text = words.capitalize() + r.choice(".!,")
                sound = tts.generate(text, sid=r.choice(speakers), speed=r.uniform(0.8, 1.3))
                path = f"phrases/{k}_{n}.wav"
                n += 1
                sf.write(path, sound.samples, sound.sample_rate)
                out.write(f"{path}\t{int(test)}\t{words}\n")
