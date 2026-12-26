"""Last orders: a slow, dark piece for Moody's Piano. Run by tools/last-orders.sh:
last-orders.py EVENTS SCORE writes the MIDI messages for the renderer, and the score for the page (notes
with hand and finger, pedals)."""
import sys, json, random, itertools, math, re
R = random.Random(7)
BPM = 54
NAMES = {'C':0,'D':2,'E':4,'F':5,'G':7,'A':9,'B':11}
def p(s):
    m = re.match(r'([A-G])([b#]*)(-?\d)', s)
    return NAMES[m[1]] + m[2].count('#') - m[2].count('b') + 12*(int(m[3])+1)
# A bar: (left, right, pedal beats). An entry: "beat:beats:notes:velocity"; the notes low to high; ~ rolls it.
B = [
# intro, una corda
("0:4:C1 C2:40 1.5:2.5:G2 Eb3:27",            "1:3:Eb4 G4 B4:29 3.67:.4:D5:36"),
("0:4:Ab1:38 1.5:2.5:Eb2 C3:26",          "0:2.6:C4 G4 D5:35 2.67:.4:C5:30 3:1:G4:33"),
("0:4:D2:36 1:3:Ab2 C3 F3:26",                "0.67:.3:Ab4:31 1:1.6:C5:38 2.67:.33:B4:32 3:.95:F4 Ab4:28"),
("0:4:G1:40 1:3:F2 B2 Eb3:28",                "0.67:2.4:Ab3 Db4 G4:30 3.33:.3:Eb5:34 3.67:.33:D5:32"),
# A
("0:4:C2:46 1:2.9:G2 Eb3:33 3:1:Bb2:30",      "0:1.6:D4 G4 C5:47 1.67:.3:Eb5:44 2:1.3:D5:50 3.33:.33:C5:41 3.67:.33:G4:37"),
("0:4:Ab1:45 1:3:Eb2 C3 G3:33",               "0:2.3:D4 Bb4:44 2.33:.3:C5:40 2.67:.3:D5:43 3:1:Eb4 G4:38"),
("0:4:D2:44 1:3:Ab2 C3 F3:33",                "0.33:.3:F4:36 0.67:.33:Ab4:40 1:.62:C5:45 1.67:.3:E5:42 2:2:F4 C5 F5:50"),
("0:4:G1:47 1:3:F2 B2 Eb3:34",                "0:.62:Eb5:47 0.67:.33:Db5:41 1:1.5:Ab4 B4:43 2.67:.3:Bb4:37 3:.6:Ab4:39 3.67:.33:F#4:35"),
("0:4:C2:47 1:3:Bb2 Eb3:33",                  "0:2.6:D4 G4:45 2:.3:C5:42 2.33:.3:Eb5:45 2.67:.3:G5:50 3:1:F#5:47"),
("0:2:F1:46 .67:1.3:Eb2 A2:32 2:2:B1:42 2.67:1.3:F2 A2 D#3:31", "0:1.6:A4 B4 G5:49 1.67:.3:F5:43 2:.6:D#5:44 2.67:.3:C#5:40 3:1:G4 B4:40"),
("0:4:Db2:45 1:3:Ab2 F3:33",                  "0:3:C4 G4 C5:44 1.67:.3:Eb5:38 2:.62:F5:43 2.67:.3:G5:42 3:.95:C6:47"),
("0:4:G1:48 1:3:F2 B2 Eb3:35",                "0:1.3:Ab4 Db5 G5:45 1.67:.3:F5:39 2:.6:Eb5:42 2.67:.3:Db5:38 3:.6:B4:40 3.67:.3:G4:35"),
# A', the line lower and thicker, blue notes
("0:4:C1 C2:52 1:3:G2 Eb3 Bb3:36",            "0.67:.3:F#4:44 1:.6:G4:53 1.67:.3:Bb4:46 2:1.6:C5:55 3.67:.3:Eb5:47"),
("0:4:Ab1:49 1:3:Eb2 C3 G3:35",               "0:.95:D5:55 1:.3:C5:46 1.33:.3:Bb4:43 1.67:.3:G4:41 2:2:F4 Bb4 D5:48"),
("0:4:D2:49 1:1.6:Ab2 C3 F3:35 2.67:1.3:Ab2 C3:29", "0.33:.2:F4:40 .5:.2:Ab4:42 .67:.3:C5:46 1:1.3:F5:57 2.33:.3:E5:47 2.67:.3:Eb5:45 3:.95:C5:43"),
("0:4:G1:50 1:3:F2 B2 Eb3:36",                "0:1.6:F4 B4 Eb5:51 1.67:.3:D5:42 2:.3:Db5:44 2.33:.3:Bb4:41 2.67:.3:Ab4:40 3:1:F#4 B4:38"),
("0:4:C2:51 1:3:Bb2 Eb3:36",                  "0:.62:G4:49 .67:.3:Bb4:46 1:.3:D5:50 1.33:.3:Eb5:51 1.67:.3:G5:55 2:1.6:Eb5 Bb5:60 3.67:.3:A5:49"),
("0:4:F1:50 .67:3.2:Eb2 A2:35",               "0:1.6:B4 D#5 G5:56 1.67:.3:F5:47 2:.3:Eb5:48 2.33:.3:C5:44 2.67:.3:B4:44 3:.95:A4:44"),
("0:4:Ab1:49 1:3:F2 C3 Eb3:35",               "0:2.6:G4 C5:46 2.67:.3:D5:43 3:.95:Eb5:47"),
("0:2:Db2:47 .67:1.3:B2 F3:33 2:2:C2:48 2.67:1.3:Bb2 E3:33", "0:1.6:G4 Eb5:49 2:.6:Ab4 Db5:47 2.67:1.3:Eb4 Ab4 C5:42"),
# B: opens, and grows
("0:4:F1 F2:58 1:3:C3 Ab3:40",                "0:1.6:E4 G4 C5:59 1.67:.3:G5:55 2:.95:Ab5:63 3:.95:G5:57"),
("0:4:Bb1:56 1:3:Ab2 D3 G3:41",               "0:1.6:B4 F5:60 1.67:.3:E5:51 2:.6:F5:54 2.67:.3:G5:55 3:.95:D5 B5:62"),
("0:4:Eb1 Eb2:58 1:3:Bb2 G3:42",              "0:2.3:Bb4 D5 F5 Bb5:63 2.33:.3:G5:52 2.67:.3:F5:51 3:.95:D5:52"),
("0:4:Ab1:55 1:3:Eb2 C3 G3:41",               "0:.6:Eb5:55 .67:.3:D5:50 1:2:G4 C5:53 3:.3:Bb4:46 3.33:.3:C5:50 3.67:.3:D5:54"),
("0:4:D1 D2:61 1:3:Ab2 C3 F3:44",             "0:1.3:F4 C5 F5:62 1.33:.3:G5:58 1.67:.3:Ab5:62 2:1.6:C5 F5 C6:70 3.67:.3:B5:59"),
("0:4:G1:62 .67:3.2:F2 B2:44",                "0:.6:Ab4 Eb5 Bb5:70 .67:.3:Ab5:59 1:.6:G5:62 1.67:.3:F5:55 2:.3:Eb5:57 2.33:.3:Db5:53 2.67:.3:B4:52 3:.95:Ab4:51"),
("0:4:C1 C2:66 1:3:G2 Eb3 B3:47",             "0:3.2:D4 G4 B4 D5:64 1.67:.3:Eb5:50 2:.6:G5:56 2.67:.3:F#5:51 3.33:.6:B4:48"),
("0:2:Gb1:56 .67:1.3:E2 Bb2:39 2:2:F1:55 2.67:1.3:Eb2 A2:37", "0:1.6:Ab4 C5 Eb5:55 2:1.6:G4 B4 D5:51 3.67:.3:C5:42"),
# A'': emptied, the soft pedal back
("0:4:E1 E2:47 1:3:B2 G3:32",                 "0:3.4:F#4 B4:42 1.67:.3:D5:37 2:1.3:G5:46 3.33:.6:F#5:38"),
("0:4:Eb1 Eb2:45 1:3:Bb2 Gb3:31",             "0:3.4:F4 Bb4:39 2:.6:D5:39 2.67:1.3:F5:42"),
("0:4:D2:44 1:3:Ab2 C3 F3:30",                "0.67:.3:E5:36 1:1.6:C5:41 2.67:.3:Ab4:34 3:.95:F4:34"),
("0:4:G1:45 1.33:2.6:F2 B2 Eb3:30",           "0:2.6:Ab3 Db4 G4:36 2.67:.3:Bb4:33 3:.95:Ab4:35"),
("0:4:C2:42 1:3:G2 Eb3:28",                   "0:1.6:D4 G4 C5:41 1.67:.3:Eb5:37 2:1.3:D5:43 3.33:.3:C5:34 3.67:.3:G4:30"),
("0:4:Ab1:40 1:3:Eb2 C3 G3:27",               "0:2.6:D4 Bb4:37 2.67:1.3:Eb4 G4:31"),
("0:4:Db2:39 1.33:2.6:Ab2 F3:26",             "0:2:C4 G4:34 2:.95:C5:35 3:.95:G5:36"),
("0:4:G1:40 1.33:2.6:F2 B2:26",               "0:2.3:Db4 Ab4 Eb5:36 2.67:.3:Db5:30 3:.95:B4:32"),
# coda
("0:4:C1 C2:40 1.5:2.5:G2 Eb3:25",            "1:3:D4 G4 B4:29 3:.95:D5:32"),
("0:4:Ab1:36 1.5:2.5:Eb2 C3:24",          "1:3:D4 G4 C5:27"),
("0:4:C1:36 2:2:G2 Eb3:22",                   "1:.3:F#5:27 1.33:2.5:G5:31"),
("0:8:C1 G1:33",                              "1.5:6:Eb4 A4 B4 D5:26 3.67:3.5:G6:25"),
]
# The bar lines in seconds: slower into the end of each phrase, a little rush in B.
assert all(21 <= p(x) <= 108 for b in B for l in b for e in re.findall(r":([A-G][^:]*):", l) for x in e.split())
def bar_bpm(i):
    b = BPM
    if 20 <= i < 26: b *= 1.07
    if i % 8 in (2, 3) and i > 3: b *= .985
    if i % 4 == 3: b *= .93
    if i in (27, 28): b *= .90
    if i >= 36: b *= .90 - .035*(i-36)
    return b
LEAD = 3.0
starts = [LEAD]
for i in range(len(B)): starts.append(starts[-1] + 240/bar_bpm(i))
def t(i, beat):
    n = int(i + beat//4); f = (beat % 4)/4
    if n >= len(B): return starts[-1] + (i + beat/4 - len(B))*240/bar_bpm(len(B)-1)
    lean = .016*math.sin(math.pi*f)          # the middle of a bar sits back
    return starts[n] + (f + lean*(1-f))*(starts[n+1]-starts[n])
notes = []
for i, (lh, rh) in enumerate(B):
    for hand, line in ((0, lh), (1, rh)):
        for e in line.split(' ') and re.findall(r'([\d.]+):([\d.]+):([A-G][^:]*):(\d+)', line):
            beat, dur, ps, vel = float(e[0]), float(e[1]), [p(x) for x in e[2].split()], int(e[3])
            t0 = t(i, beat) + R.gauss(0, .010) + (.012 if hand == 0 and beat > 0 else 0)
            t1 = t(i, beat + dur)
            assert ps == sorted(ps), (i+1, e)
            spread = (.018 if hand else .012) + R.random()*.022 + (.035 if len(ps) >= 4 else 0)
            for k, q in enumerate(ps):
                top = hand == 1 and k == len(ps)-1
                v = vel + (0 if top or len(ps) == 1 else (-8 if hand else -3*(k > 0))) + R.gauss(0, 1.8)
                on = t0 + k*spread/ (1 if len(ps) < 3 else 1.5)
                notes.append(dict(t=on, d=max(.12, t1-on-.01+R.gauss(0,.02)), p=q, v=int(max(14, min(112, v*1.18+2))), h=hand, bar=i+1))
# grace notes, slid from the black key
for bar, near, gr in ((13, 'G4', 'F#4'), (17, 'G5', 'F#5'), (21, 'G5', 'F#5'), (9, 'G5', 'F#5'), (26, 'G5', 'F#5'), (33, 'D5', 'Eb5'), (15, 'F5', 'E5')):
    c = [n for n in notes if n['bar'] == bar and n['p'] == p(near) and n['h'] == 1]
    if c: notes.append(dict(t=c[0]['t']-.075, d=.085, p=p(gr), v=max(20, c[0]['v']-14), h=1, bar=bar))
notes.sort(key=lambda n: n['t'])
# One key can't be struck while the other hand or an earlier note holds it.
last = {}
for n in notes:
    m = last.get(n['p'])
    if m and m['t']+m['d'] > n['t']-.05: m['d'] = max(.05, n['t']-.05-m['t'])
    last[n['p']] = n
# ---- fingers: a search over each hand's groups; cost = stretch against a relaxed hand, and moving it
def kx(m):
    o, s = divmod(m, 12)
    return (o*7 + [0, .55, 1, 1.45, 2, 3, 3.5, 4, 4.5, 5, 5.5, 6][s])
black = lambda m: m % 12 in (1, 3, 6, 8, 10)
REST = [0, 1.35, 2.4, 3.4, 4.35]
def fit(ps, fs, hand):
    x = [kx(q) if hand else -kx(q) for q in ps]
    root = sum(a - REST[f] for a, f in zip(x, fs))/len(ps)
    c = 0
    for a, f in zip(x, fs):
        c += (a - REST[f] - root)**2 * (.35 if f in (0, 4) else 1)
    for (a, f), (b, g) in itertools.combinations(sorted(zip(x, fs)), 2):
        if f >= g: return None
        if (b-a) < .45*(g-f): c += 6
    for q, f in zip(ps, fs):
        if f == 0 and black(q): c += 1.2
        if f == 4 and black(q): c += .25
        c += [.1, 0, 0, .1, .25][f]
    return c, root
for hand in (0, 1):
    hn = [n for n in notes if n['h'] == hand]
    groups = []
    for n in hn:
        if groups and n['t'] - groups[-1][0]['t'] < .13 and n['p'] > groups[-1][-1]['p'] and n['d'] > .1 and groups[-1][0]['d'] > .1: groups[-1].append(n)
        else: groups.append([n])
    beam = [(0, None, [], {})]
    for g in groups:
        new = []
        ps = [n['p'] for n in g]
        if hand == 0: ps_o = ps
        for cost, root, hist, held in beam:
            still = {f: (q, e) for f, (q, e) in held.items() if e > g[0]['t'] + .04 and q not in ps}
            for fs in itertools.combinations(range(5), len(ps)):
                fs = fs if hand else fs[::-1]
                conflict = [f for f in fs if f in still]
                all_p = ps + [q for f, (q, e) in still.items() if f not in fs]
                all_f = list(fs) + [f for f in still if f not in fs]
                r = fit(all_p, all_f, hand)
                extra = 4*len(conflict)
                if r is None or r[0] > 9:
                    r2 = fit(ps, fs, hand)                       # lets go of what it held; the pedal has it
                    if r2 is None: continue
                    r = (r2[0] + 5, r2[1]); keep = {}
                else: keep = {f: v for f, v in still.items() if f not in fs}
                mv = 0 if root is None else min(3, abs(r[1]-root))*.5
                # A key repeated by another finger is odd; one finger for two keys in a row is a hop.
                if hist and len(ps) == 1 and hist[-1][0] == fs and groups[len(hist)-1][-1]['p'] != ps[0]: mv += 1.2
                nh = dict(keep)
                for n, f in zip(g, fs): nh[f] = (n['p'], n['t']+n['d'])
                new.append((cost + r[0] + extra + mv, r[1], hist + [(fs, set(still)-set(keep)-set(fs) if keep != still else set(), g[0]['t'], [ (f, still[f][0]) for f in still if f not in keep])], nh))
        new.sort(key=lambda b: b[0]); beam = new[:60]
    best = beam[0]
    for g, (fs, _, tg, dropped) in zip(groups, best[2]):
        for n, f in zip(g, fs): n['f'] = f
        for f, q in dropped:                                      # the finger leaves before the next one lands
            for m in hn:
                if m['p'] == q and m.get('f') == f and m['t'] < tg < m['t']+m['d']: m['d'] = max(.08, tg-.10-m['t'])
    print('hand', hand, 'cost', round(best[0], 1), 'groups', len(groups))
# The run up in the middle is one spread chord to a hand, though too slow for the groups above.
for n in notes:
    if n['h'] == 1 and 102.1 < n['t'] < 102.35: n['f'] = {70: 0, 74: 1, 77: 2, 82: 4}[n['p']]
# ---- pedals
ped = []                                                          # (seconds, cc, value)
def ramp(t0, a, b, secs, cc=64):
    for k in range(1, 7): ped.append((t0 + secs*k/6, cc, round(a+(b-a)*k/6)))
half = {9: 2, 19: 2, 27: 2}
down = 0
for i in range(len(B)-1):
    spots = [0] + ([half[i]] if i in half else [])
    if 12 <= i < 28 and i not in half: spots.append(3)            # the thick bars clear before the last beat
    for b in spots:
        at = t(i, b)
        depth = 127 if i < 4 or i >= 28 else R.randint(96, 122)
        if down: ramp(at - .015, down, 0 if b == 0 else 30, .07)
        ramp(at + .13 + R.random()*.05, 0 if b == 0 or not down else 30, depth, .12)
        down = depth
end = starts[-1]
i = len(B)-1; at = t(i, 0); ramp(at-.015, down, 0, .07); ramp(at+.15, 0, 127, .14)
finish = starts[-1] + 4.2
ramp(finish, 127, 0, 1.1)
soft = [(1.6, 1), (t(4, 0)-.5, 0), (t(28, 0)-.35, 1), (finish+.6, 0)]
for ts, on in soft: ramp(ts, 0 if on else 127, 127 if on else 0, .18, 67)
total = finish + 3.5
with open(sys.argv[1], 'w') as f:
    for n in notes:
        f.write(f"{n['t']:.4f} 144 {n['p']} {n['v']}\n{n['t']+n['d']:.4f} 128 {n['p']} 64\n")
    for a, cc, v in ped: f.write(f"{a:.4f} 176 {cc} {v}\n")
json.dump(dict(title='Last orders', secs=round(total, 2), bars=[round(x, 3) for x in starts],
    notes=[[round(n['t'], 4), round(n['d'], 3), n['p'], n['v'], n['h'], n['f']] for n in notes],
    pedals=[[round(a, 3), cc, v] for a, cc, v in sorted(ped)]), open(sys.argv[2], 'w'), separators=(',', ':'))
print('bars', len(B), 'notes', len(notes), 'secs', round(total, 1), 'first', notes[0]['t'])
wide = [(n['bar'], n['h']) for n in notes if n['d'] < .1]
print('very short', len(wide))
