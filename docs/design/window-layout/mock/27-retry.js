// The mock of the window, 27: drop the take and record again (proposal, #retry). While recording, ⌘. drops what
// this recording has made on every armed track, with no undo step, and records again from where it started,
// pre-roll and all. Just after a recording stopped, ⌘. takes that take back and records it again. The status line
// counts the tries.
'use strict';

S.retry = { from: null, n: 1, after: null };
// where a recording started, for the next try
{
  const tickWas = extraTick;
  extraTick = dt => { if (S.recording && !S._rec) { if (S.retry.from == null) S.retry.from = S.pos; S.retry.after = null; } tickWas(dt); };
}
// what the armed tracks held before a recording landed, so that ⌘. just after can take that take back
{
  const finishWas = finishRecording;
  finishRecording = () => {
    if (S.recFrom == null || S.recTo - S.recFrom < .5) return finishWas();
    const before = T.filter(t => t.arm && t.kind === 'audio' && isShown(t)).map(t => ({ id: t.id, had: !!LANES[t.id], items: ITEMS[t.id], lanes: LANES[t.id] && LANES[t.id].slice(), comp: COMP[t.id] && COMP[t.id].map(p => p.slice()) }));
    const from = S.retry.from ?? S.recFrom;
    finishWas();
    S.retry.after = { before, from }; S.retry.from = null;
    S.msg = S.msg.replace(': it plays, and the lanes are open', '') + ' — ⌘. takes it back and records again';
    render();
  };
}
function retryNow() {
  const R = S.retry;
  if (S.recording) { // drop what this try has made: nothing lands, nothing to undo
    const from = R.from ?? S.recFrom ?? S.pos; R.n++;
    S.recFrom = null; S._rec = false; S.pos = from; S.playFrom = from;
    S.msg = `Dropped that try: recording again from bar ${Math.floor(from) + 1}, after 2 bars of pre-roll`; render(); return;
  }
  if (R.after) { // just stopped: take the take back, as undo would, and go again
    R.after.before.forEach(b => { if (b.had) { LANES[b.id] = b.lanes; COMP[b.id] = b.comp; } else { ITEMS[b.id] = b.items; delete LANES[b.id]; delete COMP[b.id]; S.lanesOpen.delete(b.id); } });
    const from = R.after.from; R.after = null; R.n++; R.from = from;
    S.pos = from; S.playFrom = from; S.recording = true; S.playing = true; S._rec = true; S.recFrom = from;
    S.msg = `Took back the take and recording again from bar ${Math.floor(from) + 1}: ⌘Z still brings the take back`; render(); return;
  }
  S.msg = '⌘. drops a take while recording, or the one just recorded: nothing was recorded since'; render();
}
win.addEventListener('keydown', e => {
  if (e.metaKey && !e.altKey && !e.shiftKey && e.key === '.') { e.preventDefault(); e.stopImmediatePropagation(); retryNow(); }
}, true);
// the status line counts the tries while recording, and says the key
{
  const statusWas = renderStatus;
  renderStatus = () => statusWas().replace('Recording 2 tracks: Guitar Left, Guitar Right', `Try ${S.retry.n} · recording Guitar Left, Guitar Right · ⌘. drops it and starts again`);
}
const resetExtrasRt = resetExtras;
resetExtras = () => { resetExtrasRt(); S.retry = { from: null, n: 1, after: null }; };

Object.assign(DEMOS, {
  retry: () => { calm(); S.loop = false; S.range = { a: 18, b: 26, on: false }; S.retry = { from: 8, n: 3, after: null }; S.pos = 11.2; S.playFrom = 8; S.recFrom = 8; S.recTo = 11.2; S._rec = true; S.recording = true; S.playing = true; S.msg = ''; },
  retryafter: () => { calm(); S.loop = false; S.range = { a: 18, b: 26, on: false }; S.pos = 8; S.playFrom = 8; S.recFrom = 8; S.recTo = 13; S.retry = { from: 8, n: 2, after: null }; finishRecording(); S.pos = 13; S.playing = false; S.recording = false; S._rec = false; },
});
