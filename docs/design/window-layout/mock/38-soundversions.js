// The mock of the window, 38: versions of Moody's own instruments and effects (proposal, #soundversions). A built-in that
// has more than one version shows the one it plays in its window's bar, beside its name (and in the mixer's fx panel). A
// press opens the list; a choice plays at once and the list stays, so versions can be compared while the song plays. A
// built-in with one version shows nothing. An item's stretching has the same choice, in its menu under Stretch.
// The versions named here are made up: the first real ones come with the first change of a sound.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.svb { flex: none; display: inline-flex; align-items: center; gap: 2px; height: 17px; padding: 0 3px 0 5px; border: 0; border-radius: 4px; background: var(--btn); color: var(--dim); font: 10px var(--f-mono); cursor: pointer; }
.svb:hover { background: var(--btnh); color: var(--text); } .svb svg { opacity: .55; }
.svb.old { color: var(--text); }
.plugwin .pt .t.rp:has(+ .svb) { margin-right: 0; } .plugwin .pt .svb { margin-right: auto; }
.detail .dh .svb { margin: 0 6px; }
.svdrop { width: 264px; padding: 6px; display: grid; gap: 2px; outline: none; }
.svdrop .r { display: grid; grid-template-columns: 14px 1fr auto; gap: 1px 6px; padding: 5px 7px; border-radius: 4px; cursor: pointer; font-size: 12px; }
.svdrop .r:hover { background: var(--btn); } .svdrop .r.on { background: var(--btn); }
.svdrop .r .c { color: var(--accent); } .svdrop .r .m { color: var(--faint); font-size: 10.5px; }
.svdrop .r .w { grid-column: 2 / 4; color: var(--dim); font-size: 11px; line-height: 1.35; }
.menu:not(:hover) > .mi.svopen > .subm { display: block; }
.svdrop .f { padding: 5px 7px 2px; color: var(--faint); font-size: 10.5px; }
</style>`);

// newest first: [version, the Moody it came with, what is different to hear]
const SV = {
  Piano: [[3, '0.4.0', 'A longer tail in the bass, a softer pedal'], [2, '0.3.0', 'Fuller below C3, less of the hammer'], [1, '0.1.0-alpha.2', 'The first']],
  Reverb: [[2, '0.3.0', 'A smoother tail; Shape is new'], [1, '0.1.0-alpha.2', 'The first']],
  stretch: [[2, '0.4.0', 'Cleaner low notes when slowed down'], [1, '0.1.0-alpha.2', 'The first']],
};
const SVS = { at: {}, open: null }; // the version each plays, by window key; the newest where none is kept
const svName = key => { const [tid, v] = key.split(':'), t = byId(tid); return v === 'inst' ? t.inst : t.fx[+v] && t.fx[+v].n; };
const svOf = key => { const L = SV[svName(key)]; return L && (SVS.at[key] || L[0][0]); };
const svChip = key => { const L = SV[svName(key)]; if (!L) return ''; const n = svOf(key), old = n !== L[0][0];
  return `<button class="svb ${old ? 'old' : ''}" data-svb="${key}" ${tip(old ? `Plays version ${n}; version ${L[0][0]} is the newest` : `Plays version ${n}, the newest`, '', 'fx.set_version')}>v${n}${ic('down', 's12')}</button>`; };

function svOpen(key, anchor) {
  if (!anchor) return; closeFloats(); hideTip();
  const L = SV[svName(key)], wr = win.getBoundingClientRect(), r = anchor.getBoundingClientRect(), sc = wr.width / win.offsetWidth || 1;
  const d = document.createElement('div'); d.className = 'pop svdrop'; d.tabIndex = -1;
  const draw = () => { const now = svOf(key); d.innerHTML = L.map(([n, m, w]) => `<div class="r ${n === now ? 'on' : ''}" data-n="${n}"><span class="c">${n === now ? '✓' : ''}</span><span>Version ${n}</span><span class="m">${n === L[0][0] ? 'newest · ' : ''}Moody ${m}</span><span class="w">${esc(w)}</span></div>`).join('') + '<div class="f">Heard at once: ↑ ↓ to compare while it plays</div>'; };
  draw(); placeFloat(d, (r.left - wr.left) / sc - 4, (r.bottom - wr.top) / sc + 4); setTimeout(() => d.focus({ preventScroll: true }), 0);
  const pick = n => { if (n === svOf(key)) return; SVS.at[key] = n; S.msg = `${svName(key)} on ${byId(key.split(':')[0]).name}: version ${n}, its settings kept`; render(); svOpen(key, svAnchor(key)); };
  d.addEventListener('pointerdown', e => { e.stopPropagation(); e.preventDefault(); const row = e.target.closest('.r'); if (row) pick(+row.dataset.n); });
  d.addEventListener('click', e => e.stopPropagation());
  d.addEventListener('keydown', e => { e.stopPropagation(); const i = L.findIndex(([n]) => n === svOf(key));
    if (e.key === 'Escape' || e.key === 'Enter') { d.remove(); focusWin(); }
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); pick(L[clamp(i + (e.key === 'ArrowDown' ? 1 : -1), 0, L.length - 1)][0]); } });
}
const svAnchor = key => win.querySelector(`.plugwin .svb[data-svb="${key}"]`) || win.querySelector(`.svb[data-svb="${key}"]`);
win.addEventListener('pointerdown', e => { const b = e.target.closest && e.target.closest('.svb'); if (b) e.stopPropagation(); }, true); // not a drag of the window
win.addEventListener('click', e => { const b = e.target.closest && e.target.closest('.svb'); if (!b) return; e.stopPropagation(); const key = b.dataset.svb; svOpen(key, b); }, true);

// where it stands: after the name in a window's bar, and in the mixer's fx panel
const drawPlugWinBeforeSv = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeSv(p); // eslint-disable-line no-func-assign
  const f = p.v !== 'inst' && byId(p.t).fx[p.v]; if (f && f.plug) return;
  const w = [...win.querySelectorAll('.plugwin')].find(d => d.dataset.pw === p.key), name = w && w.querySelector('.pt .t'); if (name) name.insertAdjacentHTML('afterend', svChip(p.key)); };
const detailHTMLBeforeSv = detailHTML;
detailHTML = () => { const h = detailHTMLBeforeSv(); return h && S.detail ? h.replace('<small>', `${svChip(S.detail.t + ':' + S.detail.i)}<small>`) : h; }; // eslint-disable-line no-func-assign

// a row a version does not have is not shown; its value is kept for when it is chosen again
const builtinInnerBeforeSv = builtinInner;
builtinInner = (t, i) => { const h = builtinInnerBeforeSv(t, i); // eslint-disable-line no-func-assign
  return t.fx[i].n === 'Reverb' && svOf(`${t.id}:${i}`) === 2 ? h + '<div class="param"><span>Shape</span><span class="v">35 %</span><div class="g" data-drag="param"><i style="width:35%"></i></div></div>' : h; };

// an item's stretching: after what it is stretched as, in its menu under Stretch
const SVI = { n: 1 };
const svLines = () => SV.stretch.map(([n]) => ({ n: `<span style="width:15px;display:inline-block">${SVI.n === n ? '✓' : ''}</span>Stretching version ${n}`, k: n === SV.stretch[0][0] ? 'newest' : '', act: 'svstretch', v: n }));
ACT2.svstretch = n => { SVI.n = +n; closeFloats(); setMsg(`Stretched with version ${n}`); };
const ctxMenuBeforeSv = ctxMenu;
ctxMenu = (...a) => { // eslint-disable-line no-func-assign
  if (a[2] !== 'item') return ctxMenuBeforeSv(...a);
  const plain = menu;
  menu = (x, y, items) => { const sub = items.find(i => i.n && Array.isArray(i.sub) && i.n.startsWith('Stretch')), at = sub ? sub.sub.findIndex(i => i.n === 'Stretch as held chords') : -1; // eslint-disable-line no-func-assign
    if (at >= 0) sub.sub.splice(at + 1, 0, '-', ...svLines()); plain(x, y, items); };
  try { return ctxMenuBeforeSv(...a); } finally { menu = plain; } // eslint-disable-line no-func-assign
};

Object.assign(DEMOS, {
  svold: () => { DEMOS.piano(); const w = S.plugwins[0]; SVS.at = { [w.key]: 1 }; setTimeout(() => svOpen(w.key, svAnchor(w.key)), 0);
    S.msg = 'A song from an older Moody: its Piano still plays version 1. Choose another and hear it at once'; },
  svnew: () => { DEMOS.piano(); SVS.at = {}; S.msg = 'A Piano added today plays the newest version'; },
  svfx: () => { calm(); byId('fx').fx = [{ n: 'Reverb', on: true }, { n: 'Compressor', on: true }]; SVS.at = { 'fx:0': 1 }; S.sel = new Set(['fx']); S.pathSel = new Set(['fx']); S.lower = false; S.msg = 'The Reverb has two versions; the Compressor has one, so it shows nothing'; openPlug('fx', 0); openPlug('fx', 1); S.plugwins[0].x = 420; S.plugwins[0].y = 130; S.plugwins[1].x = 840; S.plugwins[1].y = 130;
    setTimeout(() => svOpen('fx:0', svAnchor('fx:0')), 0); },
  svitem: () => { calm(); S.lower = false; SVI.n = 1; desel(); ITEMS.vox[0].sel = true; S.sel = new Set(['vox']); S.msg = 'An item stretched in an older Moody keeps that stretching until another version is chosen';
    setTimeout(() => { ctxMenu(420, 90, 'item', ITEMS.vox[0].label || 'Item', 'vox', ''); const s = [...win.querySelectorAll('.menu .mi')].find(m => /^\s*Stretch/.test(m.textContent)); if (s) { s.classList.add('svopen');  } }, 0); },
});
const resetExtrasSv = resetExtras;
resetExtras = () => { resetExtrasSv(); SVS.at = {}; }; // eslint-disable-line no-func-assign
