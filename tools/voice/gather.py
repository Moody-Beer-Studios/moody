"""Single words by real people out of the Multilingual Spoken Words Corpus (English, 2 to 3 GB
kept nowhere): curl <its en.tar.gz> | python gather.py. Writes mswc/<word>/*.opus: up to
3000 clips of each word there is, and a few of every other, more of those that look like one."""

import os
import random
import sys
import tarfile
from collections import Counter

from sound import WORDS

MOST, LIKE, OTHERS = 3000, 40, 3


def apart(a, b):
    """How many letters differ."""
    row = list(range(len(b) + 1))
    for i, c in enumerate(a, 1):
        before, row[0] = row[0], i
        for j, d in enumerate(b, 1):
            before, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, before + (c != d))
    return row[-1]


known, commands = set(WORDS), [w for w in WORDS[:20] if len(w) > 3]
like, kept, r = {}, Counter(), random.Random(1)
archive = tarfile.open(fileobj=sys.stdin.buffer, mode="r|gz", bufsize=1 << 20)
for member in archive:
    if not member.isfile() or not member.name.endswith(".opus"):
        continue
    word, name = member.name.split("/")[-2:]
    if word in known:
        keep = kept[word] < MOST and (r.random() < 0.6 or kept[word] < 300)
    else:
        if word not in like:
            like[word] = any(abs(len(word) - len(c)) <= 2 and apart(word, c) <= 2 for c in commands)
        keep = kept[word] < (LIKE if like[word] else OTHERS) and r.random() < 0.5
    if keep:
        kept[word] += 1
        os.makedirs(f"mswc/{word}", exist_ok=True)
        with open(f"mswc/{word}/{os.path.basename(name)}", "wb") as f:
            f.write(archive.extractfile(member).read())
    # A stream's list of what went by would fill the memory.
    if len(archive.members) > 1000:
        archive.members.clear()
print(sum(kept.values()), {w: kept[w] for w in WORDS})
