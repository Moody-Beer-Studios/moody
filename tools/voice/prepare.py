"""Every clip as 16 kHz, cut close round what is said and at one loudness: python prepare.py K,
for K from 0 to 3, side by side. Writes setK.npy, its lengths lenK.npy, and metaK.txt (held out
or not, where from, words). What the corpora hold out for tests is held out here."""

import csv
import glob
import os
import sys

import numpy as np
import soundfile as sf

from sound import RATE, WORDS, load

k, known = int(sys.argv[1]), set(WORDS)
held = set()
for path in glob.glob("splits/**/*.csv", recursive=True):
    if "test" in path or "dev" in path:
        held |= {row.get("LINK") or row.get("link") for row in csv.DictReader(open(path))}
jobs = []
for path in sorted(glob.glob("phrases/list*.txt")):
    for line in open(path):
        file, test, words = line.rstrip("\n").split("\t")
        jobs.append((file, int(test), words, "phrase"))
for file in sorted(glob.glob("mswc/*/*.opus")):
    word, name = file.split("/")[1:]
    jobs.append((file, int(f"{word}/{name}" in held), word, "mswc"))
tests = set(open("commands/testing_list.txt").read().split() + open("commands/validation_list.txt").read().split())
for folder in sorted(glob.glob("commands/[a-z]*/")):
    word = folder.split("/")[1]
    files = sorted(glob.glob(folder + "*.wav"))
    jobs += [(f, int(f.split("/", 1)[1] in tests), word, "commands") for f in (files if word in known else files[:300])]


def close(x, source):
    if source != "mswc":
        said = np.nonzero(np.abs(x) > 0.03 * np.abs(x).max())[0]
        return x[said[0] : said[-1] + 1]
    # A second round the word's middle, with bits of its neighbours: out from the middle to the quiet.
    e = np.convolve(x**2, np.ones(320) / 320, "same")[::160]
    m = max(0, len(e) // 2 - 15)
    a = b = m + int(e[m : m + 30].argmax())
    quiet = e[a] * 0.02
    while a > 0 and e[a : max(a - 5, 0) : -1].max() > quiet:
        a -= 1
    while b < len(e) - 1 and e[b : b + 5].max() > quiet:
        b += 1
    return x[max(a - 3, 0) * 160 : min(b + 3, len(e)) * 160]


sounds, lengths, meta = [], [], []
for file, test, words, source in jobs[k::4]:
    try:
        x = load(file)
    except (OSError, sf.LibsndfileError):
        continue
    if len(x) < RATE // 10 or np.abs(x).max() < 1e-3:
        continue
    x = close(x, source)
    if len(x) < RATE // 10:
        continue
    x = x / (np.sqrt((x**2).mean()) + 1e-9)
    x = x / max(1, np.abs(x).max() / 16)
    sounds.append((x * 2000).astype("int16"))
    lengths.append(len(x))
    meta.append(f"{test}\t{source}\t{words}")
np.save(f"set{k}.npy", np.concatenate(sounds))
np.save(f"len{k}.npy", np.array(lengths))
open(f"meta{k}.txt", "w").write("\n".join(meta))
