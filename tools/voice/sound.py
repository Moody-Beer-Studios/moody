"""What the other scripts share: the words, and sound as the network hears it."""

import numpy as np
import soundfile as sf
import torch
from scipy.signal import resample_poly

RATE = 16000
# In the order of `WORDS` in crates/moody-analysis/src/voice/net.rs, which comes from here.
WORDS = (
    "stop pause play record again redo undo another take next track previous keep it go back moody from to range no "
    "loop bar bars listen drop one hundred and two three four five six seven eight nine ten eleven twelve thirteen "
    "fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety zero"
).split()
OTHER = 1  # The answers: 0 is nothing, 1 another word, then the words.
ID = {word: i + 2 for i, word in enumerate(WORDS)}
ANSWERS = len(WORDS) + 2


def load(path):
    x, rate = sf.read(path, dtype="float32")
    x = x if x.ndim == 1 else x.mean(1)
    return resample_poly(x, 160, rate // 100).astype("float32") if rate != RATE else x


def bands():
    f = np.fft.rfftfreq(512, 1 / RATE)
    p = np.linspace(*(2595 * np.log10(1 + h / 700) for h in (60, 7600)), 42)
    p = 700 * (10 ** (p / 2595) - 1)
    rows = [np.minimum((f - p[i]) / (p[i + 1] - p[i]), (p[i + 2] - f) / (p[i + 2] - p[i + 1])) for i in range(40)]
    return torch.tensor(np.clip(np.stack(rows), 0, None), dtype=torch.float32)


BANDS, WINDOW = bands(), torch.hann_window(400)


def heard(x):
    """40 bands every 10 ms of a batch of sound, against its running level."""
    power = torch.stft(x, 512, 160, 400, WINDOW, return_complex=True, center=False).abs() ** 2
    y = torch.log(BANDS @ power + 1e-6)
    mean = y.mean(1)
    level, at = torch.empty_like(mean), mean[:, :20].mean(1)
    for t in range(mean.shape[1]):
        at = at + 0.01 * (mean[:, t] - at)
        level[:, t] = at
    return (y - level[:, None]) / 4


def labels(phrase):
    out = []
    for word in "".join(c for c in phrase.lower() if c.isalpha() or c == " ").split():
        i = ID.get(word, OTHER)
        if not (i == OTHER and out and out[-1] == OTHER):
            out.append(i)
    return out
