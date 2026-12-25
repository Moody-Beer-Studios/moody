"""Teaches the network to spell out what is said: python teach.py STEPS OUT.pt
[START.pt], START being where an earlier round ended. It hears
stretches of 3.2 s made up as it goes: phrases and single words after each other, close together
or apart, in a small room, with a guitar 8 dB louder to 20 dB softer, noise, and at any level."""

import glob
import os
import random
import sys
import time

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

from sound import ANSWERS, ID, OTHER, RATE, heard, labels, load

LONG, BATCH = int(3.2 * RATE), 64
FIRST_NUMBER = ID["one"]


class Block(nn.Module):
    """Each channel over time on its own, then all channels at once, added to what came in."""

    def __init__(self, wide, tall, ahead):
        super().__init__()
        self.l, self.r = tall - 1 - ahead, ahead
        self.d, self.a = nn.Conv1d(wide, wide, tall, groups=wide, bias=False), nn.BatchNorm1d(wide)
        self.p, self.b = nn.Conv1d(wide, wide, 1, bias=False), nn.BatchNorm1d(wide)

    def forward(self, x):
        return x + F.relu(self.b(self.p(self.a(self.d(F.pad(x, (self.l, self.r)))))))


class Net(nn.Module):
    def __init__(self, wide=160, blocks=10):
        super().__init__()
        self.i, self.n = nn.Conv1d(40, 96, 5, 2, bias=False), nn.BatchNorm1d(96)
        self.j, self.m = nn.Conv1d(96, wide, 5, 2, bias=False), nn.BatchNorm1d(wide)
        # Four of them look a frame (40 ms) ahead.
        self.b = nn.Sequential(*[Block(wide, 9, int(n % 2 == 0 and n < 8)) for n in range(blocks)])
        self.o = nn.Conv1d(wide, ANSWERS, 1)

    def forward(self, x):
        x = F.relu(self.n(self.i(F.pad(x, (4, 0)))))
        x = F.relu(self.m(self.j(F.pad(x, (4, 0)))))
        return self.o(F.dropout(self.b(x), 0.1, self.training))


class Clips:
    """What prepare.py wrote: the clips held out, or the rest."""

    def __init__(self, test):
        # What is held out is little: read from the disk, by several at once.
        self.sound = [np.load(f"set{k}.npy", mmap_mode="r" if test else None) for k in range(4)]
        self.phrases, self.words, self.others = [], {}, []
        for k in range(4):
            lengths = np.load(f"len{k}.npy")
            ends = np.cumsum(lengths)
            for n, line in enumerate(open(f"meta{k}.txt")):
                held, source, words = line.rstrip("\n").split("\t")
                if held != str(int(test)):
                    continue
                clip = (k, int(ends[n] - lengths[n]), int(ends[n]))
                if source == "phrase":
                    self.phrases.append((clip, words))
                elif words in ID:
                    self.words.setdefault(words, []).append(clip)
                else:
                    self.others.append(clip)
        self.commands = [(c, p) for c, p in self.phrases if all(w in ID for w in p.split())]

    def get(self, clip):
        k, start, end = clip
        return np.array(self.sound[k][start:end], dtype="float32") / 2000


def stretch(clips, guitars, r):
    """One made up stretch of sound, and the words in it."""
    x, said, at = np.zeros(LONG, "float32"), [], int(r.uniform(0, 0.5) * RATE)
    for _ in range(6 if r.random() < 0.88 else 0):
        q = r.random()
        if q < 0.42:
            clip, words = r.choice(clips.phrases if q < 0.25 else clips.commands)
            new = labels(words)
        elif q < 0.80:
            # The words of commands three times as often as the numbers.
            word = r.choice([w for w in clips.words for _ in range(3 if ID[w] < FIRST_NUMBER else 1)])
            clip, new = r.choice(clips.words[word]), [ID[word]]
        else:
            clip, new = r.choice(clips.others), [OTHER]
        v = clips.get(clip) * 10 ** (r.uniform(-4, 4) / 20)
        if at + len(v) > LONG:
            break
        x[at : at + len(v)] += v
        at += len(v) + int((r.uniform(0, 0.12) if r.random() < 0.45 else r.uniform(0.12, 1.4)) * RATE)
        said += [] if new == [OTHER] and said[-1:] == [OTHER] else new
        if r.random() < 0.25:
            break
    if r.random() < 0.4:  # A small room.
        m = int(RATE * r.uniform(0.05, 0.35))
        h = np.random.randn(m) * np.exp(-6 * np.arange(m) / m) * r.uniform(0.02, 0.12)
        h[0] = 1
        x = np.fft.irfft(np.fft.rfft(x, 65536) * np.fft.rfft(h, 65536))[:LONG].astype("float32")
    if r.random() < 0.8:
        g = r.choice(guitars)
        o = r.randrange(0, len(g) - LONG)
        g = g[o : o + LONG].astype("float32")
        x = x + g / (np.sqrt((g**2).mean()) + 1e-4) * 10 ** (-r.uniform(-8, 20) / 20)
    x = x + np.random.randn(LONG).astype("float32") * 10 ** r.uniform(-3, -1.1)
    if r.random() < 0.5:  # A duller or a sharper microphone.
        x[1:] = x[1:] + r.uniform(-0.6, 0.6) * x[:-1]
    return x * 10 ** r.uniform(-1.2, 0.6), said


class Batches(torch.utils.data.IterableDataset):
    def __init__(self, clips, guitars):
        self.clips, self.guitars = clips, guitars

    def __iter__(self):
        seed = torch.utils.data.get_worker_info().id + torch.initial_seed() % 1000
        r = random.Random(seed)
        np.random.seed(seed)
        torch.set_num_threads(1)
        while True:
            made = [stretch(self.clips, self.guitars, r) for _ in range(BATCH)]
            with torch.no_grad():
                x = heard(torch.tensor(np.stack([x for x, _ in made])))
            for n in range(BATCH):  # A few bands missing.
                band = r.randrange(40)
                x[n, band : band + r.randrange(7)] = 0
            yield x, torch.tensor(sum((y for _, y in made), [])), torch.tensor([len(y) for _, y in made])


if __name__ == "__main__":
    start, steps, out = time.time(), int(sys.argv[1]), sys.argv[2]
    torch.manual_seed(len(sys.argv))
    torch.set_num_threads(2)
    # Players 0 to 3 of GuitarSet; 4 and 5 are held out.
    guitars = [(load(f) * 8000).clip(-32000, 32000).astype("int16") for f in sorted(glob.glob("guitar/0[0-3]*.wav"))]
    loader = torch.utils.data.DataLoader(Batches(Clips(False), guitars), batch_size=None, num_workers=2, prefetch_factor=4)
    net, mean, again = Net(), 0, len(sys.argv) > 3
    if again:
        net.load_state_dict(torch.load(sys.argv[3]))
    optimiser = torch.optim.AdamW(net.parameters(), 2e-3, weight_decay=1e-3)
    pace = torch.optim.lr_scheduler.OneCycleLR(optimiser, 2e-3 if again else 4e-3, steps, pct_start=0.05 if again else 0.15)
    for n, (x, said, counts) in zip(range(steps), loader):
        p = net(x).log_softmax(1).permute(2, 0, 1)
        loss = F.ctc_loss(p, said, torch.full((BATCH,), p.shape[0]), counts, zero_infinity=True)
        optimiser.zero_grad()
        loss.backward()
        nn.utils.clip_grad_norm_(net.parameters(), 5)
        optimiser.step()
        pace.step()
        mean = 0.98 * mean + 0.02 * loss.item() if n else loss.item()
        if n % 200 == 0:
            print(n, round(mean, 3), f"{time.time() - start:.0f} s", flush=True)
        if n % 1000 == 999 or n == steps - 1:
            torch.save(net.state_dict(), out)
    os._exit(0)  # The loader's processes never end by themselves.
