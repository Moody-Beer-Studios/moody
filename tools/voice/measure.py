"""How well the network does with voices and players it was not taught with: python measure.py
NET.pt. Decodes as crates/moody-analysis/src/voice.rs does (its constants are here too)."""

import glob
import random
import sys
from collections import Counter
from multiprocessing import Pool

import numpy as np
import torch

from sound import ID, OTHER, RATE, WORDS, heard, labels, load
from teach import Clips, Net

SPELLED, SURE, QUIET, QUIET_LONGER, QUIET_HALFWAY, APART, STEP = 0.3, 0.5, 0.24, 0.6, 1.0, 0.7, 0.04
FIXED = {
    w: w
    for w in "stop,pause,again,another take,record,play,next track,previous track,no range,go back,take it back,listen,"
    "next one,keep it,drop it".split(",")
} | {"redo": "again", "undo": "take it back"}
OPENERS = {"from", "range", "bar", "bars"}
ONES, TENS = WORDS[-1:] + [WORDS[26]] + WORDS[29:47], WORDS[47:55]
WHILE_RECORDING = {"stop", "pause", "again", "another take"}
GUITAR = (None, 0, -5)  # How far the guitar is under the voice, in dB.
PARTS = 4


def number(w):
    if "hundred" in w:
        at = w.index("hundred")
        hundreds = 1 if at == 0 else ONES.index(w[0]) if at == 1 and w[0] in ONES[1:10] else None
        rest = w[at + 1 :]
        rest = rest[1:] if rest[:1] == ["and"] else rest
        if hundreds is None or (not rest and w[-1] == "and"):
            return None
        more = number(rest) if rest else 0
        return hundreds * 100 + more if more is not None and more < 100 else None
    if len(w) == 1:
        return ONES.index(w[0]) if w[0] in ONES else 20 + 10 * TENS.index(w[0]) if w[0] in TENS else None
    if len(w) == 2 and w[0] in TENS and w[1] in ONES[1:10]:
        return 20 + 10 * TENS.index(w[0]) + ONES.index(w[1])


def bars(w):
    skip = next((n for n, x in enumerate(w) if x not in OPENERS), len(w))
    skip += 1 if skip and w[skip : skip + 1] == ["to"] else 0
    w = w[skip:]
    for n in range(1, len(w)):
        if w[n] in ("to", "two") or skip and w[n] in ("bar", "bars"):
            after = w[n + 1 :]
            while after[:1] and after[0] in ("bar", "bars"):
                after = after[1:]
            a, b = number(w[:n]), number(after) if after else None
            if a and b and b > a:
                return f"bars {a} to {b}"


def command(w):
    return FIXED.get(" ".join(w)) or bars(w)


def may_go_on(w):
    longer = any(len(k.split()) > len(w) and k.split()[: len(w)] == w for k in FIXED)
    numbers = OPENERS | {"to", "hundred", "and"} | set(ONES) | set(TENS)
    return not w or longer or all(x in numbers for x in w)


def decode(answers):
    """(command, when its first word was first spelled, how likely, when it was decided)."""
    out, said, last, other = [], [], 0, -9
    for n, (x, likely) in enumerate(zip(answers.argmax(1), answers.max(1))):
        now, x = (n + 1) * STEP, int(x) if likely >= SPELLED else 0
        if x and said and last == x:
            said[-1][1:3] = [max(said[-1][1], likely), now]
        elif x:
            said.append([x, likely, now, now])
        last = x
        if not said:
            continue
        # One word not known before a range is taken for its "from".
        unclear = len(said) > 1 and said[0][0] == OTHER
        words = None if any(s[0] == OTHER for s in said[unclear:]) else [WORDS[s[0] - 2] for s in said[unclear:]]
        words = words[1:] if words and words[0] == "moody" else words
        does = (bars if unclear else command)(words) if words is not None else None
        longer = QUIET_LONGER if does else QUIET_HALFWAY
        if now - said[-1][2] < (longer if words is not None and may_go_on(words) else QUIET):
            continue
        if does and said[0][3] - other > APART:
            out.append((does, said[0][3], min(s[1] for s in said), now))
        else:
            other = said[-1][2]
        said = []
    return out


def part(args):
    path, k = args
    torch.set_num_threads(1)
    net = Net()
    net.load_state_dict(torch.load(path))
    net.eval()
    clips, r, counts, late = Clips(True), random.Random(k), Counter(), []
    guitars = [load(f) for f in sorted(glob.glob("guitar/0[45]*.wav"))]

    def answers(x):
        with torch.no_grad():
            return net(heard(torch.tensor(x)[None])).softmax(1)[0].T.numpy()

    def row(chosen, under, slot):
        """Clips after each other, each in a slot of its own, over a guitar that plays on."""
        x, ends = np.random.randn(int(len(chosen) * slot * RATE)).astype("float32") * 0.003, []
        for n, clip in enumerate(chosen):
            v, at = clips.get(clip)[: int((slot - 1) * RATE)], int((n * slot + 0.6) * RATE)
            x[at : at + len(v)] += v
            ends.append((at + len(v)) / RATE)
        if under is not None:
            g = np.resize(np.concatenate(r.sample(guitars, min(len(guitars), int(len(x) / RATE / 15) + 2))), len(x)).copy()
            for i in range(0, len(x), RATE * 4):  # Evenly loud, so that no pause of the player helps.
                s = g[i : i + RATE * 4]
                g[i : i + RATE * 4] = s / (np.sqrt((s**2).mean()) + 1e-3)
            x += g * 10 ** (-under / 20)
        return x * 0.1, ends

    def commands(name, chosen, slot=4.0):
        random.Random(5).shuffle(chosen)
        chosen = chosen[k::PARTS][:60]
        for under in GUITAR:
            x, ends = row([c for c, _ in chosen], under, slot)
            all_heard = decode(answers(x))
            for n, (_, phrase) in enumerate(chosen):
                want = command([w for w in phrase.split() if w != "moody"])
                here = [h for h in all_heard if n * slot <= h[1] - 0.1 < (n + 1) * slot]
                right = [h for h in here if h[0] == want]
                sure = any(h[2] >= SURE for h in right)
                counts[name, under, "said"] += 1
                counts[name, under, "heard"] += sure
                counts[name, under, "asked"] += bool(right) and not sure
                counts[name, under, "taken for another"] += any(h[0] != want and h[2] >= SURE for h in here)
                late.extend(h[3] - ends[n] for h in right[:1])

    said = [(c, p) for c, p in clips.commands if command([w for w in p.split() if w != "moody"])]
    commands("computer voices, commands", [s for s in said if "to" not in s[1].split()])
    commands("computer voices, bar numbers", [s for s in said if "to" in s[1].split()], 6.5)
    pick = random.Random(3)
    real = [(c, w) for w in ("stop", "pause", "play", "record", "again", "undo") for c in clips.words.get(w, [])]
    pick.shuffle(real)
    real = [s for n, s in enumerate(real) if sum(t[1] == s[1] for t in real[:n]) < 160]
    commands("real people, single words", real)
    commands("real people, stop again pause", [s for s in real if s[1] in WHILE_RECORDING])

    def nothing(name, x):
        """Sound with no command in it."""
        counts[name, "seconds"] += len(x) / RATE
        for h in decode(answers(x)):
            if h[2] >= SURE:
                counts[name, "a word that counts while recording" if h[0] in WHILE_RECORDING else "another command"] += 1

    random.Random(7).shuffle(clips.others)
    for n in range(0, 500, 125):
        nothing("real people, other single words", row(clips.others[k::PARTS][n : n + 125], None, 1.8)[0])
    sentences = [c for c, p in clips.phrases if OTHER in labels(p)]
    random.Random(8).shuffle(sentences)
    nothing("computer voices, sentences", row(sentences[k::PARTS][:150], None, 5.0)[0])
    for g in guitars[k::PARTS]:
        nothing("guitar alone", (g / (np.sqrt((g**2).mean()) + 1e-4) * 0.1).astype("float32"))
    return counts, late


if __name__ == "__main__":
    assert all(w in ID for w in ONES + TENS) and number(["ninety", "nine"]) == 99
    with Pool(PARTS) as pool:
        parts = pool.map(part, [(sys.argv[1], k) for k in range(PARTS)])
    total = sum((c for c, _ in parts), Counter())
    for name in dict.fromkeys(key[0] for key in total if len(key) == 3):
        for under in GUITAR:
            n = total[name, under, "said"]
            rest = ", ".join(f"{100 * total[name, under, k] / n:.1f}% {k}" for k in ("heard", "asked", "taken for another"))
            print(f"{name}, guitar {under if under is None else -under} dB: {rest}, of {n}")
    for name in dict.fromkeys(key[0] for key in total if len(key) == 2):
        found = {key[1]: v for key, v in total.items() if len(key) == 2 and key[0] == name and key[1] != "seconds"}
        print(f"{name}, {total[name, 'seconds'] / 60:.0f} min: {found or 'nothing'}")
    print("from the end of a command to the decision, s:", np.percentile(sum((x for _, x in parts), []), [10, 50, 90]).round(2))
