// The tours: for each live window, the state it starts in, the steps (what is said, and what the hand does), and
// what to try after. Words follow the docs' own. A step's third part is how long it rests before the next.
'use strict';

const pick = (tid, i) => { desel(); const l = ITEMS[tid]; l[i].sel = true; };
const sel = (...ids) => { S.sel = new Set(ids); S.pathSel = new Set(ids); };
const editor = (tid, i, notes) => { S.ed.tid = tid; S.ed.i = i; S.lower = true; S.panel = 'editor'; S.focus = 'editor'; S.lowerH = innerHeight - 30; if (notes) ITEMS[tid][i].notes = notes; };
const at = handFor(-1).at;

// ---------- the window ----------
TOURS.window = {
  shows: ' ', yours: 'Yours. Double-click the Keys part to open it, press Space to play, ⌘1 for the mixer.', keys: [], keeps: true,
  setup() { S.lowerH = 250; S.hidden = new Set(['click']); },
  steps: [
    ['Along the top: the transport, the position, the tempo and signature, and the snap.', async P => { await P.show('.topbar', 2400); }, 100],
    ['Under it the song’s own lanes: the ruler, the sections, the signature, the tempo.', async P => { await P.show('.globals', 2400); }, 100],
    ['Then the tracks: their headers on the left …', async P => { await P.show('.hdr.nh[data-zone="header"]', 2000); }, 100],
    ['… and what they play on the right.', async P => { P.dark(); await P.to(at.lane('gl', 6)); await P.to(at.lane('vox', 10), 900); }, 500],
    ['Space plays, and Space again goes back to where you started.', async P => { await P.key('Space', ' '); await P.wait(2600); await P.key('Space', ' '); }, 500],
    ['A double click on a MIDI item opens its notes in the Editor, in the lower part.', async P => { await P.twice(at.lane('bass', 5)); }, 1700],
    ['The lower part holds one panel at a time: ⌘1 puts the Mixer there.', async P => { await P.key('⌘ 1', '1', { meta: true }); }, 1700],
    ['The status line says what the last action did, and what is playing.', async P => { await P.show('.status', 2200); }, 300],
  ],
};

// ---------- recording ----------
TOURS.record = {
  shows: 'no-pinned', rate: 1.6, yours: 'Click a header to arm it, put the playhead somewhere in the ruler, and press R.',
  setup() { only('gl', 'drums', 'vox'); ITEMS.gl = [ITEMS.gl[0]]; cutList(ITEMS.gl, 8); ITEMS.gl.pop(); ITEMS.vox = []; S.pos = 8; S.glanes.tempo = false; S.glanes.signature = false; },
  steps: [
    ['Click a track’s header. Selecting it arms it: its R lights up.', async P => { await P.click(at.el('.hdr[data-t="gl"] .nm')); }],
    ['Press R. Two bars run in first, so you can find the beat.', async P => { await P.key('R', 'r'); await P.until(() => S.recording); }, 100],
    ['From the bar you chose it records. What you played before it is kept too, behind the take’s edge.', async P => { await P.until(() => S.pos > 11.9 || !S.recording); }, 0],
    ['Space stops, and the playhead goes back for another go.', async P => { await P.key('Space', ' '); }, 1600],
  ],
};
TOURS.loop = {
  shows: 'no-pinned', rate: 2.4, yours: 'Draw a range in the ruler, L to loop it, R to record, Space to stop.',
  setup() { only('gl', 'drums'); S.glanes.tempo = false; S.glanes.signature = false; cutList(ITEMS.gl, 8); ITEMS.gl.pop(); sel('gl'); armSel(); S.pos = 4; },
  steps: [
    ['Draw a range in the lower half of the ruler.', async P => { await P.drag(at.ruler(8), at.ruler(12), 900); }],
    ['L loops it. R records, with the range as the punch.', async P => { await P.key('L', 'l'); await P.key('R', 'r'); await P.until(() => S.recording); }, 0],
    ['Every time round is a take of its own …', async P => { await P.until(() => LANES.gl && LANES.gl.length > 1); await P.wait(900); }, 0],
    ['… until you stop.', async P => { await P.until(() => LANES.gl && LANES.gl.length > 2); await P.key('Space', ' '); }, 900],
    ['Three takes, in lanes under the track. The last one plays.', async P => { await P.to(at.lane('gl', 10, .5, 'lane', 0)); await P.to(at.lane('gl', 10, .5, 'lane', 2), 900); }, 1600],
  ],
};
TOURS.takes = {
  yours: 'Drag along a take to make it play there, ⌥-click one to choose it whole, drag a cut in the top row.', keys: ['alt'],
  setup() { only('gr'); byId('gtr').open = true; S.lanesOpen.add('gr'); S.glanes.tempo = S.glanes.signature = false; COMP.gr = [[4, 8, 0], [8, 12, 2], [12, 16, 0]]; },
  steps: [
    ['Three takes. The track’s own row, at the top, shows what plays.', async P => { await P.to(at.lane('gr', 10, .5)); }, 1300],
    ['Drag along a take, and it plays over the stretch you dragged.', async P => { await P.drag(at.lane('gr', 8.5, .5, 'lane', 1), at.lane('gr', 10, .5, 'lane', 1), 1200); }],
    ['Another line from another take.', async P => { await P.drag(at.lane('gr', 11, .5, 'lane', 0), at.lane('gr', 12, .5, 'lane', 0), 900); }],
    ['The line between two pieces is a handle: drag it to move the cut. No audio moves.', async P => { await P.drag(at.lane('gr', 10, .6), at.lane('gr', 9.25, .6), 1000); }],
    ['Hold ⌥ and drag away from the cut for a crossfade.', async P => { await P.to(at.lane('gr', 9.25, .6)); await P.hold('alt'); await P.drag(null, at.lane('gr', 9.75, .6), 800); await P.free(); }],
    ['⌥-click a take to have all of it.', async P => { await P.to(at.lane('gr', 10.6, .5, 'lane', 2)); await P.hold('alt'); await P.click(at.lane('gr', 10.6, .5, 'lane', 2)); await P.free(); }],
    ['S in a lane’s header plays that take alone.', async P => { await P.click(at.el('.hdr.sub [data-act="audition"]', .5, .5, 1)); await P.wait(900); await P.click(at.el('.hdr.sub [data-act="audition"]', .5, .5, 1)); }],
  ],
};

// ---------- editing ----------
const twoTracks = () => { only('gl', 'vox'); S.glanes.tempo = S.glanes.signature = false; byId('gtr').open = true; };
TOURS.items = {
  yours: 'Drag the items, their edges, their top corners and the middle of their top edge. ⌘Z takes a change back.', keys: ['alt', 'meta', 'ctrl'],
  setup() { twoTracks(); ITEMS.gl = [aud(2, 6, 'Riff', 11)]; ITEMS.vox = [aud(8, 12, 'Chorus', 32, 'voice')]; },
  steps: [
    ['The body: drag it to move the item. It snaps to the grid.', async P => { await P.drag(at.lane('gl', 4), at.lane('gl', 5), 900); }],
    ['With ⌥ held the drag leaves a copy.', async P => { await P.to(at.lane('gl', 5)); await P.hold('alt'); await P.drag(null, at.lane('gl', 10), 1000); await P.free(); }],
    ['An edge: drag it to trim. What is trimmed away is still there.', async P => { const e = at.by(at.lane('gl', 12, .75), -3, 0); await P.drag(e, at.lane('gl', 10.5, .75), 800); await P.drag(at.by(at.lane('gl', 10.5, .75), -3, 0), at.lane('gl', 12, .75), 800); }],
    ['A top corner: drag it sideways for a fade.', async P => { await P.drag(at.by(at.lane('vox', 8, .04), 5, 4), at.by(at.lane('vox', 9.5, .04), 0, 4), 900); await P.drag(at.by(at.lane('vox', 12, .04), -6, 4), at.by(at.lane('vox', 11, .04), 0, 4), 800); }],
    ['The middle of the top edge: up is louder, down is quieter.', async P => { const g = at.by(at.lane('vox', 10, .04), 0, 3); await P.drag(g, at.by(g, 0, 60), 900); const d = at.by(at.lane('vox', 10, .04), 0, 3); await P.drag(d, at.by(d, 0, -40), 700); }],
  ],
};
TOURS.cut = {
  yours: 'Hold ⌥ and click to cut. Select two pieces that touch and press G to join them.', keys: ['alt', 'shift'],
  setup() { twoTracks(); only('gl'); ITEMS.gl = [aud(3, 13, 'Guitar L', 11)]; S.glanes.sections = true; },
  steps: [
    ['⌥ turns the pointer into scissors: click where you want the cut.', async P => { await P.to(at.lane('gl', 6)); await P.hold('alt'); await P.click(at.lane('gl', 6)); await P.free(); }],
    ['S cuts what is selected at the playhead.', async P => { await P.click(at.ruler(10, 5)); await P.key('S', 's'); }],
    ['The pieces are items of their own. This one goes quiet with M …', async P => { desel(); await P.click(at.lane('gl', 8)); await P.key('M', 'm'); await P.wait(700); await P.key('M', 'm'); }],
    ['… or moves. Where two items overlap, they crossfade.', async P => { await P.drag(at.lane('gl', 8), at.lane('gl', 7.5), 900); }],
    ['Back in its place it can be joined again: select the pieces and press G.', async P => { await P.drag(at.lane('gl', 8), at.lane('gl', 8.5), 700); await P.click(at.lane('gl', 4.5)); await P.hold('shift'); await P.click(at.lane('gl', 8)); await P.click(at.lane('gl', 11.5)); await P.free(); await P.key('G', 'g'); }],
  ],
};
TOURS.range = {
  yours: 'Draw a range with ⇧⌥ over the tracks or in the ruler, then ⌥⌘D repeats it and ⇧⌫ takes it out.', keys: ['shift', 'alt'], bars: 21,
  setup() { only('gl', 'drums', 'bass', 'vox'); S.glanes.tempo = S.glanes.signature = false; },
  steps: [
    ['Hold ⇧⌥ and drag over the tracks: a stretch of time, across all of them.', async P => { await P.to(at.lane('gl', 8)); await P.hold('shift', 'alt'); await P.drag(null, at.lane('drums', 12), 1000); await P.free(); }],
    ['⌥⌘D repeats it: another chorus, and the outro moves along.', async P => { await P.key('⌥ ⌘ D', 'd', { alt: true, meta: true }); }, 1900],
    ['Now the intro’s last two bars.', async P => { await P.drag(at.ruler(2), at.ruler(4), 800); }],
    ['⇧⌫ takes that time out. Everything after it moves up, on every track.', async P => { await P.key('⇧ ⌫', 'Backspace', { shift: true }); }, 1900],
  ],
};
TOURS.stretch = {
  yours: 'Hold ⌘⌥ and drag a hit to where it should be. ⌃-drag an edge stretches the whole item.', keys: ['ctrl', 'meta', 'alt'], bars: 9,
  setup() { twoTracks(); only('gl'); ITEMS.gl = [aud(1, 5, 'Riff', 11)]; },
  steps: [
    ['Hold ⌃ and drag an edge: the item is stretched as a whole. The pitch stays.', async P => { const e = at.by(at.lane('gl', 5, .7), -3, 0); await P.to(e); await P.hold('ctrl'); await P.drag(null, at.lane('gl', 7, .7), 1100); await P.free(); }],
    ['And back again.', async P => { const e = at.by(at.lane('gl', 7, .7), -3, 0); await P.to(e); await P.hold('ctrl'); await P.drag(null, at.lane('gl', 5, .7), 800); await P.free(); }, 600],
    ['With ⌘⌥ held, a click puts a warp marker on the sound.', async P => { await P.to(at.lane('gl', 2, .6)); await P.hold('meta', 'alt'); await P.click(at.lane('gl', 2, .6)); await P.click(at.lane('gl', 4, .6)); }],
    ['A drag takes hold of the sound and moves it. The markers beside it stay where they are.', async P => { await P.drag(at.lane('gl', 3, .6), at.lane('gl', 3.4, .6), 1200); await P.free(); }],
    ['A marker is moved later by the small flag at its foot.', async P => { const f = at.by(at.lane('gl', 3.4, 1), 0, -7); await P.drag(f, at.by(f, -PXB * .25, 0), 900); }],
  ],
};

// ---------- MIDI ----------
const chordNotes = () => CHORDS.slice(0, 2).flatMap((c, i) => c.map(p => ({ s: i * 4, d: 2, p, v: 92, ch: 1 })));
TOURS.notes = {
  lower: true, sound: true, yours: 'Hold ⌥ and drag to draw a note, ⌥-click one to delete it. Drag notes, or their ends.', keys: ['alt', 'shift', 'meta'],
  setup() { ITEMS.bass = [mk(0, 2, 'Chords', 40, { notes: chordNotes() })]; S.ed.grid = { v: .5, n: 1, m: 1 }; editor('bass', 0); S.pos = 0; },
  steps: [
    ['Hold ⌥ and drag in an empty place to draw a note, as long as you like.', async P => { await P.to(at.note(2.1, 59)); await P.hold('alt'); await P.drag(null, at.note(3.4, 59), 900); await P.free(); }],
    ['Drag a note to move it.', async P => { await P.drag(at.note(2.7, 59), at.note(3.2, 62), 900); }],
    ['Drag its end to make it shorter or longer.', async P => { const n = notesOf('bass', edItem()).find(q => q.sel); await P.drag(at.note(n.s + n.d, n.p, -2), at.note(n.s + n.d - .5, n.p, -2), 700); }],
    ['⌥-click takes it away.', async P => { const n = notesOf('bass', edItem()).find(q => q.sel); await P.to(at.note(n.s + n.d / 2, n.p)); await P.hold('alt'); await P.click(at.note(n.s + n.d / 2, n.p)); await P.free(); }],
    ['Select a chord with ⇧ …', async P => { await P.click(at.note(1, 52)); await P.hold('shift'); for (const p of [55, 59, 64]) await P.click(at.note(1, p), 260); }, 500],
    ['… and ⇧-drag the start of one of its notes: the chord is strummed, like a hand across strings.', async P => { await P.drag(at.note(0, 52, 2), at.note(0, 52, 60), 1300); await P.free(); }],
    ['The lane under the notes is how hard they are played.', async P => { const v = at.vel(4, 92); await P.drag(v, at.vel(4, 50), 800); }],
  ],
};
TOURS.drumgrid = {
  lower: true, sound: true, keeps: true, rate: 1, yours: 'It keeps playing. ⌥-click to draw hits and to take them away.', keys: ['alt'],
  setup() { const beat = []; for (let s = 0; s < 8; s++) beat.push({ s, d: .25, p: 42, v: 92 }); [0, 4].forEach(s => beat.push({ s, d: .25, p: 36, v: 112 })); ITEMS.drums = [mk(0, 2, 'Beat', 20, { notes: beat })]; S.ed.grid = { v: .5, n: 1, m: 1 }; editor('drums', 0); S.range = { a: 0, b: 2, on: true }; S.loop = true; },
  steps: [
    ['A row for every drum. Space plays, and you draw while it goes round.', async P => { await P.key('Space', ' '); }, 1200],
    ['⌥-click draws a hit: a snare on two and four.', async P => { await P.hold('alt'); for (const s of [1, 3, 5, 7]) await P.click(at.note(s, 38, 3), 330); await P.free(); }, 1000],
    ['Some kicks between them.', async P => { await P.hold('alt'); for (const s of [2.5, 5.5]) await P.click(at.note(s, 36, 3), 420); await P.free(); }, 1000],
    ['⌥-click on a hit takes it away.', async P => { await P.to(at.note(7, 42)); await P.hold('alt'); await P.click(at.note(7, 42)); await P.free(); }, 900],
    ['Taller is louder: drag in the lane under them.', async P => { for (const s of [2, 6]) await P.drag(at.vel(s, 92), at.vel(s, 50), 380); }, 2600],
  ],
};
// Two hands on the pads: beats from the start, pad, how hard. The pads are 2 × 4: kick, snare, low tom, high tom in
// the row nearest you, closed hat, open hat, ride and crash above it.
const tap = (P, list, cv) => list.map(([b, pad, hard, stay = 80]) => ({ b, go: () => P.finger(pad, hard, stay, cv) }));
async function together(P, hits) { // plays the hits in time with the song, which goes round two bars
  let was = S.pos; const flying = [], left = new Set(hits.filter(h => h.b < was * 4 - .1)); let due = hits.filter(h => !left.has(h)); // begun halfway: the first beats wait for the next time round
  await P.until(() => {
    if (S.pos < was - .5) { due = [...due.map(h => ({ ...h, b: -1 })), ...left]; left.clear(); } was = S.pos;
    due = due.filter(h => S.pos * 4 < h.b - .02 || (flying.push(h.go()), false));
    return !due.length && !left.size;
  }, 60000);
  await Promise.all(flying);
}
TOURS.trackpad = {
  lower: true, sound: true, keeps: true, shows: 'no-top no-pinned big-pad', yours: 'Press the pads: harder in the middle. What you play goes into the grid as it loops.',
  setup() { S.bpm = 104; ITEMS.drums = [mk(0, 2, 'Beat', 20, { notes: [] })]; S.ed.grid = { v: .25, n: 1, m: 1 }; editor('drums', 0); S.ed.tp = 'play'; S.range = { a: 0, b: 2, on: true }; S.loop = true; },
  steps: [
    ['The trackpad, cut into pads. A finger lands, and its drum plays.', async P => { for (const [i, h] of [[0, .9], [1, .8], [4, .6], [5, .7]]) { await P.finger(i, h, 130); await P.wait(330); } }, 500],
    ['How hard it lands is how loud it is.', async P => { for (const h of [.2, .45, .7, 1]) { await P.finger(1, h, 130); await P.wait(300); } }, 500],
    ['With the song going round, every hit is written where you played it: kick and snare …', async P => { S.pos = S.playFrom = 0; play(false); await together(P, tap(P, [[0, 0, .95], [1, 1, .85], [2.5, 0, .75], [3, 1, .9], [4, 0, .95], [5, 1, .85], [5.5, 0, .6], [6.5, 0, .8], [7, 1, .95]])); }, 0],
    ['… then the hats on top, next time round.', async P => { await together(P, tap(P, Array.from({ length: 16 }, (_, i) => [i / 2, i === 15 ? 5 : 4, i % 2 ? .3 : .65]))); }, 0],
    ['It is a beat. The notes are in the grid, to fix or to keep.', async P => { await P.until(() => S.pos > 1.9); await P.until(() => S.pos < .3); await P.until(() => S.pos > 1.95); play(); }, 800],
  ],
};
TOURS.padnotes = {
  lower: true, sound: true, shows: 'no-top no-pinned big-pad', yours: 'Press the pads. Every one is in the song’s key, so there are no wrong notes.',
  setup() { S.bpm = 100; ITEMS.bass = [mk(0, 2, 'Keys', 40, { notes: [] })]; S.ed.grid = { v: .5, n: 1, m: 1 }; editor('bass', 0); S.ed.tn = 'play'; Object.assign(tnSet(), { lay: 'strip', oct: 3, hold: 'sustain', move: 'cc1' }); S.range = { a: 0, b: 2, on: true }; S.loop = true; },
  steps: [
    ['On a track with notes the pads are the song’s key: no wrong ones among them.', async P => { for (const i of [0, 2, 4, 7]) { await P.finger(i, .7, 260, '#tnpad'); await P.wait(120); } }, 600],
    ['A note lasts as long as the finger stays.', async P => { S.pos = S.playFrom = 0; play(false); await together(P, tap(P, [[0, 0, .8, 700], [1.5, 2, .6, 220], [2, 3, .7, 460], [3, 4, .8, 460], [4, 6, .85, 750], [5.5, 4, .6, 220], [6, 3, .7, 460], [7, 2, .7, 330]], '#tnpad')); play(); }, 800],
    ['Cut into chords: the bass in the row nearest you, the triads above it.', async P => { TND.last = ''; tnSet().lay = 'chords'; render(); await P.wait(700); for (const i of [7, 12, 9, 13]) { await P.finger(i, .75, 480, '#tnpad'); await P.wait(140); } }, 1000],
  ],
};

// ---------- tracks and fx ----------
TOURS.headers = {
  yours: 'Drag along the M or S buttons, a level or a pan knob. Click the triangle to fold the folder.', keeps: true,
  setup() { S.glanes.tempo = S.glanes.signature = false; delete LANES.gr; delete COMP.gr; ITEMS.gr = [aud(4, 16, 'Guitar R', 12)]; S.hidden = new Set(['click']); S.playing = true; S.pos = S.playFrom = 6; S.range = { a: 4, b: 16, on: true }; S.loop = true; },
  steps: [
    ['M mutes a track, S plays it alone.', async P => { await P.click(at.el('.hdr[data-t="drums"] .tl.m')); await P.wait(500); await P.click(at.el('.hdr[data-t="drums"] .tl.m')); await P.click(at.el('.hdr[data-t="vox"] .tl.s')); await P.wait(700); await P.click(at.el('.hdr[data-t="vox"] .tl.s')); }],
    ['Press one and drag down: the others get the same.', async P => { await P.drag(at.el('.hdr[data-t="gl"] .tl.m'), at.el('.hdr[data-t="bass"] .tl.m'), 900); await P.wait(500); await P.drag(at.el('.hdr[data-t="gl"] .tl.m'), at.el('.hdr[data-t="bass"] .tl.m'), 800); }],
    ['The level: drag it for the volume, double-click for 0 dB.', async P => { const l = at.el('.hdr[data-t="vox"] .lvb', .7, .5); await P.drag(l, at.by(l, -34, 0), 800); await P.wait(300); await P.drag(at.el('.hdr[data-t="vox"] .lvb', .5, .5), at.by(at.el('.hdr[data-t="vox"] .lvb', .5, .5), 28, 0), 700); }],
    ['The knob beside it is the pan.', async P => { const k = at.el('.hdr[data-t="bass"] .hk'); await P.drag(k, at.by(k, 34, 0), 700); await P.wait(200); await P.drag(at.el('.hdr[data-t="bass"] .hk'), at.by(at.el('.hdr[data-t="bass"] .hk'), -54, 0), 800); }],
    ['A track with tracks in it is a folder, and their bus. The triangle folds it.', async P => { await P.click(at.el('[data-act="fold"]')); await P.wait(1100); await P.click(at.el('[data-act="fold"]')); }],
  ],
};
TOURS.fx = {
  yours: 'Drag the EQ’s bands. Click an effect’s dot in the list to turn it off and on.', keeps: true,
  setup() { only('drums', 'vox', 'bass'); S.glanes.tempo = S.glanes.signature = false; sel('vox'); armSel(); byId('vox').arm = false; byId('vox').fx[0].bands = undefined; },
  steps: [
    ['The fx button in a header opens that track’s chain.', async P => { await P.click(at.el('.hdr[data-t="vox"] [data-act="fxpop"]')); }],
    ['A dot turns one off and on.', async P => { await P.click(at.el('.pop [data-act="bypass"]', .5, .5, 2)); await P.wait(700); await P.click(at.el('.pop [data-act="bypass"]', .5, .5, 2)); }],
    ['A click on a name opens its window.', async P => { await P.click(at.el('.pop .irow[data-act="plug"] .name', .3, .5, 0)); const p = S.plugwins[0]; if (p) { p.x = Math.min(innerWidth - 380, 330); p.y = 20; render(); } }],
    ['In the EQ each band is a handle: sideways for the pitch, up and down for how much.', async P => { const h = n => at.el('.plugwin g.h circle', .5, .5, n); await P.drag(h(2), at.by(h(2), 26, -16), 1000); await P.drag(h(1), at.by(h(1), -18, 14), 900); }],
    ['Its name is a list as well: another effect can take its place in the chain.', async P => { await P.click(at.el('.plugwin .t.rp')); }, 2200],
  ],
};

// ---------- automation, mixing ----------
TOURS.automation = {
  yours: '⌥-click adds or deletes a point. Drag points, the line between two, or a band around several.', keys: ['alt', 'shift'],
  setup() { only('vox'); S.glanes.tempo = S.glanes.signature = false; AE.on = true; AUTO.vox[0].pts = [[4, -4], [7.5, -4], [8, 0], [12, 0], [12.5, -4], [15.5, -4]]; byId('vox').auto = 'read'; sel(); },
  steps: [
    ['A shows the automation: here the vocal’s level over the song.', async P => { await P.key('A', 'a'); }],
    ['⌥-click on the line adds a point. Drag it on while you have it.', async P => { await P.to(at.value('vox', 10, 0)); await P.hold('alt'); await P.drag(null, at.value('vox', 10, -7), 900); await P.free(); }],
    ['Drag a point to move it.', async P => { await P.drag(at.point('vox', 3), at.value('vox', 10.5, 3), 900); }],
    ['Drag the line between two points to lift that stretch. The rest stays.', async P => { await P.drag(at.point('vox', 0, 0, .5), at.value('vox', 5.75, -9), 900); }],
    ['Drag around several points to select them …', async P => { await P.drag(at.value('vox', 7.2, 5.6), at.value('vox', 11.4, -10), 900); }, 500],
    ['… and the handles tilt them, or scale them all at once.', async P => { await P.drag(at.box('vox', 'tm'), at.by(at.box('vox', 'tm'), 0, 26), 900); await P.drag(at.box('vox', 'tr'), at.by(at.box('vox', 'tr'), 0, 18), 800); }],
  ],
};
TOURS.mixer = {
  lower: true, keeps: true, yours: 'Drag the faders and pans, click a curve for its EQ, and try Path at the top left.',
  setup() { S.lower = true; S.panel = 'mixer'; S.lowerH = innerHeight; sel('vox'); S.playing = true; S.pos = S.playFrom = 8; S.range = { a: 4, b: 16, on: true }; S.loop = true; S.hidden = new Set(['click']); delete LANES.gr; delete COMP.gr; ITEMS.gr = [aud(4, 16, 'Guitar R', 12)]; },
  steps: [
    ['A strip for every track. The fader lies over the level it sets.', async P => { const f = at.el('.strip[data-t="vox"] .cap'); await P.drag(f, at.by(f, 0, 46), 900); await P.wait(300); await P.drag(at.el('.strip[data-t="vox"] .cap'), at.by(at.el('.strip[data-t="vox"] .cap'), 0, -54), 800); }],
    ['The knob above it is the pan.', async P => { const k = at.el('.strip[data-t="bass"] .knob'); await P.drag(k, at.by(k, 0, -34), 800); }],
    ['The curve at the top is the EQ: a click opens it beside the strips.', async P => { await P.click(at.el('.strip[data-t="vox"] svg.eq')); }, 700],
    ['Its bands move under the pointer, and the curve on the strip follows.', async P => { const h = at.el('.detail g.h circle', .5, .5, 2); await P.drag(h, at.by(h, 16, -16), 1000); }],
    ['Path shows only where the selected track’s sound goes: here the vocal, and the reverb it is sent to.', async P => { S.detail = null; render(); await P.click(at.el('[data-act="mmode"][data-v="path"]')); }, 2200],
  ],
};
TOURS.render = {
  yours: 'Tick what you want against what stretch of the song, and press Render.',
  setup() { S.hidden = new Set(['click']); S.task.render = { x: 6, y: 6 }; S.rtick = new Set(['master:song']); S.rset.Normalize = 0; },
  steps: [
    ['A tick is a file: what to render down the side, which stretch of the song along the top.', async P => { await P.to(at.el('[data-v="master:song"]')); }],
    ['The whole mix, and the chorus of the drums and the vocal by themselves.', async P => { for (const v of ['drums:sec:chorus', 'vox:sec:chorus']) await P.click(at.el(`[data-act="rtick"][data-v="${v}"]`)); }],
    ['Loudness brings every file to the same level.', async P => { await P.click(at.el('[data-act="rset"][data-v="Normalize:2"]')); }],
    ['Render, and the files draw themselves as they are written. You can carry on meanwhile.', async P => { await P.click(at.el('.rgo')); await P.wait(4600); }, 1800],
  ],
};

// ---------- the palette ----------
TOURS.palette = {
  yours: 'Press ⌘K and type a few letters of what you want to do.', keys: [],
  setup() { only('gl', 'drums', 'vox'); S.glanes.tempo = S.glanes.signature = false; pick('vox', 1); },
  steps: [
    ['⌘K opens the palette.', async P => { await P.key('⌘ K', 'k', { meta: true }); }, 700],
    ['Type a few letters of what you want: here “rev”, for reverse.', async P => { for (const c of ['r', 're', 'rev', 'reve']) { const i = win.querySelector('#palq'); i.value = c; i.dispatchEvent(new Event('input', { bubbles: true })); await P.wait(260); } }, 1500],
    ['Return does it. The key beside a name does the same without the palette.', async P => { await P.key('Return', 'Enter', { on: win.querySelector('#palq') }); }, 1800],
  ],
};

startUp();
