// The mock of the window, 52: a footswitch, a pad or a program change that runs an action (proposal, #midiactions).
// Wherever an action waits for a key (Settings › Keys, ⌘B in the palette) it takes a switch as well: step on it. Its tag
// stands beside the key; a click on the tag says when it runs and from where. A free pad of the drawn controller can run
// an action too. The footswitch at the bottom stands in for the one on the floor, and works by touch.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.maf { position: absolute; z-index: 62; left: 50%; bottom: 36px; transform: translateX(-50%); width: 452px; height: 86px; border-radius: 12px; background: #2b2a28; color: #d8d4cc; box-shadow: 0 8px 26px rgba(0,0,0,.35); font: 10.5px var(--f-ui); }
.maf p { position: absolute; left: 14px; top: 8px; margin: 0; opacity: .75; }
.maf i { position: absolute; top: 30px; width: 98px; height: 42px; border-radius: 6px; background: #5d5953; display: grid; place-items: center; font: 10.5px var(--f-ui); color: #f3efe6; cursor: pointer; touch-action: none; user-select: none; }
.maf i.dn { background: var(--accent); color: #171614; }
.mak { display: flex; gap: 4px; align-items: center; flex-wrap: wrap; justify-content: flex-end; width: 100%; }
.win .mak .key { min-width: 46px; height: 24px; padding: 0 8px; border-radius: 4px; background: var(--groove); box-shadow: inset 0 0 0 1px var(--line); font: 11px var(--f-mono); color: var(--text); display: inline-flex; align-items: center; justify-content: center; }
.win .mak .key.none { color: var(--faint); } .win .mak .key:hover { box-shadow: inset 0 0 0 1px var(--hedge); }
.win .mak .key.wait { box-shadow: inset 0 0 0 1px var(--accent); color: var(--accent); font-family: var(--f-ui); }
.win .matag { height: 18px; padding: 0 6px; border-radius: 4px; font: 10.5px var(--f-mono); color: var(--accent); background: color-mix(in srgb, var(--accent) 18%, transparent); display: inline-flex; align-items: center; gap: 4px; }
.win .matag:hover { background: color-mix(in srgb, var(--accent) 30%, transparent); } .matag small { font: 10px var(--f-ui); opacity: .8; }
.pal .prow .matag { flex: none; margin-left: 6px; height: 16px; }
.setw .srow.maw { background: color-mix(in srgb, var(--accent) 7%, transparent); }
.ct .nm.act span { color: var(--accent); }
.win .ctfoot .maact { margin-left: 8px; }
</style>`);

// What the floor sends: two switches that spring back, one that stays down until the next tap, and a program change
const MASW = [['a', 'CC 64', 'Left'], ['b', 'CC 65', 'Right'], ['c', 'CC 66', 'Stays down'], ['p', 'Program 5', 'Program 5']];
const MAWHEN = { press: 'When pressed', release: 'When let go', both: 'At each tap' };
const MAKEYS = ['transport.toggle_play', 'transport.toggle_record', 'transport.retry', 'transport.capture', 'cursor.next_section', 'transport.toggle_loop', 'marker.add', 'tempo.set', 'lanes.toggle_all', 'item.split_at_cursor'];
const MA = { b: [], desk: false, wait: null, dn: new Set(), taken: '' };
for (const c of [{ n: 'Drop the take and record again', id: 'transport.retry', k: '⌘.', alias: 'retry, discard, again', f: () => retryNow() },
  { n: 'Go to the next section', id: 'cursor.next_section', k: '', alias: 'next section', f: () => { const at = [0, 2, 14, 18, 26].find(x => x > S.pos + .01); setPos(at ?? 0); } }]) if (!CMDS.some(x => x.id === c.id)) CMDS.push(c);
const maCmd = id => CMDS.find(c => c.id === id), maOf = c => MA.b.filter(b => b.id === c.id), maName = b => b.args ? `${maCmd(b.id).n} ${b.args}` : maCmd(b.id).n;
const maTag = b => `<button class="matag" data-act="matag" data-v="${MA.b.indexOf(b)}" ${tip(`${b.m} runs it ${MAWHEN[b.on].toLowerCase()}. Click for when, from where, and to take it off`)}>${b.m}${b.on === 'press' ? '' : `<small>${b.on === 'release' ? 'let go' : 'each tap'}</small>`}</button>`;
const maDraw = () => { render(); };

function maHear(m, down) { // a message comes in: it is what waits, or it runs what it is bound to
  const P = S.pal, w = MA.wait || (P && P.mode === 'bind' && { id: P.cmd.id, args: P.args });
  if (w) {
    if (!down) return; const other = MA.b.find(b => b.m === m && !(b.id === w.id && b.args === w.args));
    if (other && MA.taken !== m) { MA.taken = m; const says = `${m} runs ${maName(other)}. Step on it again to move it here`; if (P) P.taken = `${says} · Esc goes back`; S.msg = says; return maDraw(); }
    MA.b = MA.b.filter(b => b.m !== m); const b = { id: w.id, args: w.args, m, on: m === 'CC 66' ? 'both' : 'press', any: false }; MA.b.push(b); MA.wait = null; MA.taken = ''; if (P) closePal();
    S.msg = `${m} runs ${maName(b)} from now on: written to keymap.toml`; return maDraw();
  }
  const b = MA.b.find(x => x.m === m); if (!b) { if (down) setMsg(`${m} runs nothing: it goes to the armed track, as always`); return; }
  if (b.on === 'press' ? !down : b.on === 'release' ? down : false) return;
  const c = maCmd(b.id); if (c.id === 'tempo.set' && b.args) S.bpm = +b.args; if (c.f && !b.args) c.f(); S.msg = `${m}: ${maName(b)}`; maDraw();
}

function maRows() {
  const list = MAKEYS.map(maCmd).filter(Boolean), rows = [];
  for (const c of list) { const plain = MA.b.filter(b => b.id === c.id && !b.args), w = MA.wait && MA.wait.id === c.id && !MA.wait.args;
    if (!c.args) rows.push([c.n, c.id, c, plain, w]); MA.b.filter(b => b.id === c.id && b.args).forEach(b => rows.push([maName(b), c.id, c, [b], false])); }
  return rows.map(([n, id, c, bs, w]) => `<div class="srow ${w ? 'maw' : ''}"><div>${esc(n)}<small>${id}</small></div><div><div class="mak">${bs.map(maTag).join('')}<button class="key ${w ? 'wait' : c.k && !bs.some(b => b.args) ? '' : 'none'}" data-act="makey" data-v="${id}" ${tip('Click, then press a key or step on a switch')}>${w ? 'Press a key, or step on a switch' : c.k && !bs.some(b => b.args) ? c.k : 'none'}</button></div></div></div>`).join('');
}
const drawSettingsBeforeMa = drawSettings;
drawSettings = () => { // eslint-disable-line no-func-assign
  drawSettingsBeforeMa(); if (S.settings !== 'Keys') return; const m = win.querySelector('.setw .main'); m.querySelectorAll('.srow').forEach(r => r.remove());
  m.insertAdjacentHTML('beforeend', maRows()); win.querySelector('.setw .sft').textContent = 'A click on a key waits for another one, or for a switch · Esc stops waiting · to give an action options first, use the palette';
};

const drawPalBeforeMa = drawPal;
drawPal = () => { // eslint-disable-line no-func-assign
  drawPalBeforeMa(); const P = S.pal, d = win.querySelector('.pal'); if (!P || !d) return;
  if (P.mode === 'bind') { d.querySelector('.pq').innerHTML = `<span>Press the key, or step on the switch, for <b>${esc(P.cmd.n)}${P.args ? ' ' + esc(P.args) : ''}</b></span>`; if (!P.taken) d.querySelector('.phint').textContent = 'Any key with its modifiers, a pad, a footswitch or a program change · Esc goes back'; }
  if (P.mode === 'options') { const h = d.querySelector('.phint'); if (h && !/⌘B/.test(h.textContent)) h.textContent += ' · ⌘B binds it with these'; }
};
const fillPalBeforeMa = fillPal;
fillPal = () => { // eslint-disable-line no-func-assign
  fillPalBeforeMa(); const P = S.pal; if (!P || P.mode !== 'search') return; const h = win.querySelector('.pal .phint'); h.textContent = h.textContent.replace('binds a key', 'binds a key or a switch');
  const rows = palRows(); win.querySelectorAll('.pal .prow[data-v]').forEach(r => { const c = rows[+r.dataset.v]?.c, bs = c ? maOf(c) : []; if (bs.length) r.querySelector('.k').insertAdjacentHTML('beforebegin', `<span style="margin-left:auto">${bs.map(b => `<span class="matag">${b.m}</span>`).join(' ')}</span>`); if (bs.length) r.querySelector('.k').style.marginLeft = '0'; });
};
window.addEventListener('keydown', e => { // before the palette: ⌘B with the options filled in; and a key for the row that waits
  const P = S.pal; if (P && P.mode === 'options' && e.metaKey && e.key.toLowerCase() === 'b') { e.preventDefault(); e.stopImmediatePropagation(); P.args = win.querySelector('#palf0').value.trim() || P.cmd.args[0][1]; P.mode = 'bind'; P.taken = ''; return drawPal(); }
  if (!MA.wait || P) return; if (['Meta', 'Shift', 'Alt', 'Control'].includes(e.key)) return; e.preventDefault(); e.stopImmediatePropagation();
  const c = maCmd(MA.wait.id); MA.wait = null; if (e.key === 'Escape') { S.msg = ''; return maDraw(); }
  c.k = (e.shiftKey ? '⇧' : '') + (e.ctrlKey ? '⌃' : '') + (e.altKey ? '⌥' : '') + (e.metaKey ? '⌘' : '') + (e.key === ' ' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key); S.msg = `${c.n} is now on ${c.k}: written to keymap.toml`; maDraw();
}, true);

Object.assign(ACT2, {
  makey: v => { MA.wait = MA.wait && MA.wait.id === v ? null : { id: v }; MA.taken = ''; S.msg = MA.wait ? `${maCmd(v).n} waits for a key or a switch` : ''; maDraw(); },
  matag: (v, t, el) => { const b = MA.b[+v], pick = (n, on, act, x) => ({ n, k: on ? '✓' : '', act, v: `${v}:${x}` });
    asMenu(el, [{ h: `${b.m} · ${maName(b)}` }, ...Object.entries(MAWHEN).map(([k, n]) => pick(n, b.on === k, 'maon', k)), '-', pick(`From ${b.m.startsWith('Note') ? 'MiniLab II' : 'FS-6 Footswitch'}, channel 1`, !b.any, 'mafrom', ''), pick('From any input and channel', b.any, 'mafrom', '1'), '-', { n: 'Take it off', act: 'marm', v }]); },
  maon: v => { const [i, on] = v.split(':'); MA.b[+i].on = on; closeFloats(); S.msg = `${MA.b[+i].m} runs ${maName(MA.b[+i])} ${MAWHEN[on].toLowerCase()}`; maDraw(); },
  mafrom: v => { const [i, any] = v.split(':'); MA.b[+i].any = !!any; closeFloats(); maDraw(); },
  marm: v => { const [b] = MA.b.splice(+v, 1); closeFloats(); S.msg = `${b.m} goes to the armed track again`; maDraw(); },
});

// ---------- the footswitch on the floor ----------
const drawOverlaysBeforeMa = drawOverlays;
drawOverlays = () => { // eslint-disable-line no-func-assign
  drawOverlaysBeforeMa(); win.querySelectorAll('.maf').forEach(x => x.remove()); if (!MA.desk) return;
  win.insertAdjacentHTML('beforeend', `<div class="maf"><p>Stands in for the footswitch on your floor: step on it</p>${MASW.map(([k, , n], i) => `<i data-ma="${k}" class="${MA.dn.has(k) ? 'dn' : ''}" style="left:${14 + i * 108}px">${n}</i>`).join('')}</div>`);
};
window.addEventListener('pointerdown', e => {
  const k = win.contains(e.target) && e.target.closest('[data-ma]'); if (!k || e.button) return; e.preventDefault(); e.stopPropagation(); hideTip(); closeFloats();
  const id = k.dataset.ma, m = MASW.find(s => s[0] === id)[1], latch = id === 'c', down = !(latch && MA.dn.has(id)); if (down) MA.dn.add(id); else MA.dn.delete(id);
  const show = () => win.querySelectorAll('[data-ma]').forEach(x => x.classList.toggle('dn', MA.dn.has(x.dataset.ma))); show(); maHear(m, down); show();
  if (latch) return; const up = () => { window.removeEventListener('pointerup', up, true); window.removeEventListener('pointercancel', up, true); MA.dn.delete(id); if (id !== 'p') maHear(m, false); show(); };
  window.addEventListener('pointerup', up, true); window.addEventListener('pointercancel', up, true);
}, true);

// ---------- a pad of the drawn controller ----------
const maPad = c => MA.b.find(b => b.m === nlName(c));
const ctNameBeforeMa = ctName;
ctName = (it, T) => { // eslint-disable-line no-func-assign
  const b = !T.length && it.c >= 100 && it.c < 200 && maPad(it.c); if (!b || CT.lay) return ctNameBeforeMa(it, T);
  return `<span class="nm act" data-ctn="${it.c}" ${tip(`${b.m} runs ${maName(b)}. Click for when, and to take it off`)}><span>${esc(b.short || maName(b))}</span><small>Moody</small></span>`;
};
const ctAskBeforeMa = ctAsk;
ctAsk = () => { const b = CT.tie >= 100 && !ctTies(CT.tie).length && maPad(CT.tie), c = CT.tie; if (!b || CT.run) return ctAskBeforeMa(); CT.tie = null; ctSync(); ACT2.matag(MA.b.indexOf(b), '', win.querySelector(`.ct [data-ctn="${c}"]`)); }; // eslint-disable-line no-func-assign
const ctFootBeforeMa = ctFoot;
ctFoot = () => { const h = ctFootBeforeMa(); return CT.tie == null || CT.lay || CT.tie < 100 ? h : h.replace('<span class="gap">', ctBt('Run an action…', 'maact') + '<span class="gap">').replace('or touch another control', 'or'); }; // eslint-disable-line no-func-assign
const ctDoBeforeMa = ctDo;
ctDo = (d, v, e) => { if (d !== 'maact') return ctDoBeforeMa(d, v, e); const c = CT.tie; CT.tie = null; ctStop(); MA.pad = c; openPal(); win.querySelector('#palq').placeholder = `What ${nlName(c)} runs`; }; // eslint-disable-line no-func-assign
const runCmdBeforeMa = runCmd;
runCmd = (c, how) => { if (MA.pad == null) return runCmdBeforeMa(c, how); const m = nlName(MA.pad); MA.pad = null; MA.b = MA.b.filter(b => b.m !== m); MA.b.push({ id: c.id, m, on: 'press', any: false }); closePal(); S.msg = `${m} runs ${c.n} from now on`; maDraw(); }; // eslint-disable-line no-func-assign
const closePalBeforeMa = closePal;
closePal = () => { MA.pad = null; closePalBeforeMa(); }; // eslint-disable-line no-func-assign
const ctStrikeBeforeMa = ctStrike;
ctStrike = (c, down) => { const b = !CT.lay && CT.tie == null && !ctTies(c).length && maPad(c); if (!b) return ctStrikeBeforeMa(c, down); if (down) CT.dn.add(c); else CT.dn.delete(c); maHear(b.m, down); ctSync(); }; // eslint-disable-line no-func-assign

// ---------- the states ----------
const resetExtrasMa = resetExtras;
resetExtras = () => { resetExtrasMa(); Object.assign(MA, { b: [], desk: false, wait: null, dn: new Set(), taken: '', pad: null }); }; // eslint-disable-line no-func-assign
const maB = (id, m, on = 'press', args, short) => ({ id, m, on, args, short, any: false });
const MASET = () => [maB('transport.toggle_record', 'CC 64'), maB('transport.retry', 'CC 65')];
Object.assign(DEMOS, {
  midiact: () => { calm(); MA.desk = true; MA.b = [MASET()[0]]; MA.wait = { id: 'transport.retry' }; S.settings = 'Keys'; S.msg = 'Drop the take and record again waits for a key or a switch'; },
  midiactrec: () => { calm(); MA.desk = true; MA.b = [...MASET(), maB('cursor.next_section', 'CC 66', 'both'), maB('tempo.set', 'Program 5', 'press', '127')]; S.lower = false; S.loop = false; S.pos = 2; S.msg = 'Left records and stops, Right drops the take, the third goes to the next section at each tap'; },
  midiactpal: () => { calm(); MA.desk = true; MA.b = MASET(); S.pal = { mode: 'options', q: '', hi: 0, cmd: maCmd('tempo.set') }; S.msg = 'Fill in the tempo, then ⌘B, then step on a switch'; },
  midiactpad: () => { ctDemo('Two pads run Moody’s actions. Press the name of a free pad, then “Run an action…”'); MA.b = [maB('transport.toggle_record', 'Note 44', 'press', undefined, 'Record'), maB('cursor.next_section', 'Note 45', 'press', undefined, 'Next')]; },
});
