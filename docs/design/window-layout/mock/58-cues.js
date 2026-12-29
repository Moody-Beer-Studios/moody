// The mock of the window, 58: headphone mixes (proposal, #cues). A window with a column for the main mix and one for each
// musician: the outputs it plays to, how loud it is, and a level for each track. A mix is the main mix until a level in it is
// moved; from then on that level is the mix's own. Solo, dim and the master leave it alone. Drag a level; double click: as in the main mix.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.owin[data-ow="cues"] .ot .where { display: none; }
.cqw { flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--panel); font-size: 12px; }
.cqg { display: grid; grid-template-columns: var(--cols); }
.cqg > div { min-width: 0; box-sizing: border-box; }
.cqh { padding: 10px 8px 10px 10px; border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 6px; }
.cqh.mx { border-left: 1px solid var(--line); } .cqh.off { opacity: .55; }
.cqh .nm { font-weight: 600; font-size: 13px; height: 20px; line-height: 20px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.cqh .nm input { width: 100%; box-sizing: border-box; font: inherit; color: var(--text); background: var(--groove); border: 1px solid var(--accent); border-radius: 4px; height: 20px; padding: 0 4px; }
.cqh .to { font-size: 11px; color: var(--dim); height: 22px; line-height: 22px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.win .cqh button.to { all: unset; box-sizing: border-box; height: 22px; line-height: 20px; padding: 0 7px; border: 1px solid var(--line); border-radius: 5px; background: var(--groove); font-size: 11px; color: var(--text); cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.win .cqh button.to:hover { border-color: var(--hedge); } .win .cqh button.to.gone { border: 1px dashed var(--armed); color: var(--armed); background: none; }
.cqh .bt { display: flex; gap: 4px; } .win .cqh .bt .sbt { height: 22px; } .win .cqh .bt .sbt.hear { background: var(--accent); color: var(--bg); font-weight: 600; } .win .cqh .bt .sbt.mu { background: var(--armed); color: #fff; }
.cqb { overflow: auto; min-height: 0; padding: 4px 0 6px; }
.cqn { display: flex; align-items: center; gap: 7px; height: 28px; padding-left: 10px; } .cqn.ch { padding-left: 27px; color: var(--dim); }
.cqn i { width: 3px; height: 16px; border-radius: 2px; background: var(--c); flex: none; } .cqn span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.win .cqn button { all: unset; width: 14px; height: 20px; display: grid; place-items: center; color: var(--dim); cursor: pointer; margin-left: auto; margin-right: 8px; }
.cqc { height: 28px; display: flex; align-items: center; gap: 5px; padding: 0 8px 0 10px; } .cqc.mx { border-left: 1px solid var(--line); }
.cql { position: relative; flex: 1; height: 18px; cursor: ew-resize; touch-action: none; font: 11px/18px var(--f-mono); }
.cql u { position: absolute; left: 0; right: 42px; top: 3px; bottom: 3px; background: var(--groove); border-radius: 3px; overflow: hidden; } .cqh .cql { flex: none; } .cql i { position: absolute; left: 0; top: 0; bottom: 0; background: var(--dim); opacity: .16; } .cql b { position: absolute; right: 0; font-weight: 400; color: var(--faint); } .cql s { position: absolute; top: 0; bottom: 0; width: 2px; margin-left: -1px; background: var(--faint); }
.cql.own i { background: var(--accent); opacity: .3; } .cql.own b { color: var(--text); } .cql.own s { background: var(--accent); }
.cql.main b { color: var(--dim); } .cql.none i, .cql.none s { display: none; } .cql.out b { text-decoration: line-through; } .cql.out i, .cql.out s { display: none; }
.win .cqc .sw { all: unset; width: 12px; height: 18px; display: grid; place-items: center; cursor: pointer; flex: none; } .cqc .sw::before { content: ''; width: 6px; height: 6px; border-radius: 50%; background: var(--meter); } .cqc .sw.o::before { background: none; box-shadow: inset 0 0 0 1.5px var(--dim); }
.cqf { border-top: 1px solid var(--line); padding: 8px 10px; color: var(--dim); font-size: 11px; line-height: 1.45; }
.win .word.cqgone, .win .sbt.cqgone { color: var(--armed); box-shadow: inset 0 0 0 1px var(--armed); } .win .word.cqhear, .win .sbt.cqhear { background: var(--accent); color: var(--bg); }
.cqadd { padding: 10px; }
</style>`);

// a mix: name, the first of its two outputs, its own level, muted, and a level for each track that has one of its own
const CQ0 = () => ({ hear: null, open: new Set(['gtr']), edit: null, mixes: [] });
const cqTwo = () => [
  { n: 'Drummer', out: 3, vol: 0, mute: false, own: { click: 6, gtr: -4 }, off: {} },
  { n: 'Guitarist', out: 5, vol: -3, mute: false, own: { vox: 3, click: -8, gl: -6 }, off: { fx: true } }];
const CQ = CQ0();
const cqOuts = o => `Outputs ${o}–${o + 1}`, cqDev = () => AS_OUT[asOut()];
const cqGone = m => m.out + 1 > cqDev().ch, cqAnyGone = () => CQ.mixes.some(cqGone);
const cqWhy = m => `${cqOuts(m.out)} are not on ${cqDev().n}, which has ${cqDev().ch}`;
const cqHas = (m, t) => m.own[t.id] !== undefined;
const cqVal = (m, t) => cqHas(m, t) ? m.own[t.id] : t.parent ? -150 : t.vol;
const cqSay = () => { const g = CQ.mixes.filter(cqGone); return g.length === 1 ? `${g[0].n}’s mix is silent: ${cqWhy(g[0]).toLowerCase().replace(cqDev().n.toLowerCase(), cqDev().n)}` : `${g.length} headphone mixes are silent: ${cqDev().n} has ${cqDev().ch} outputs`; };
function cqCell(k, t) { // k: a mix's place, or −1 for the main mix
  const m = CQ.mixes[k], main = k < 0, own = !main && cqHas(m, t), off = !main && !!m.off[t.id], v = main ? t.vol : cqVal(m, t), none = !main && !!t.parent && !own;
  const txt = none ? '+' : (t.parent && !main ? '+ ' : '') + dbText(v), folder = t.parent && byId(t.parent).name;
  const says = main ? `${t.name} in the main mix: the same level as in its header` : off ? `${t.name} is not in ${m.n}’s mix` : none ? `Heard as part of ${folder}. Drag to add more of it for ${m.n}` : own ? (t.parent ? `Added for ${m.n}, on top of ${folder} — double click takes it away` : `${m.n}’s own level: the main mix no longer moves it — double click for the main mix’s`) : 'As in the main mix, and moves with it — drag for a level of its own';
  return `<div class="cqc ${main ? '' : 'mx'}">${main ? '' : none ? '<span class="sw" style="visibility:hidden"></span>' : `<button class="sw ${off ? 'o' : ''}" data-act="cqoff" data-v="${k}:${t.id}" ${tip(off ? 'Bring it into this mix' : 'Leave it out of this mix')}></button>`}<div class="cql ${main ? 'main' : own ? 'own' : ''} ${none ? 'none' : ''} ${off ? 'out' : ''}" data-cq="${k}:${t.id}" ${tip(says)}><u><i style="width:${dbToPos(v) * 100}%"></i><s style="left:${dbToPos(v) * 100}%"></s></u><b>${txt}</b></div></div>`;
}
function cqWindow() {
  const M = CQ.mixes, rows = T.filter(t => !t.parent || CQ.open.has(t.parent));
  const head = M.map((m, k) => `<div class="cqh mx" data-cqm="${k}"><span class="nm" ${tip('Double click to rename; right click for more')}>${CQ.edit === k ? `<input value="${esc(m.n)}">` : esc(m.n)}</span>
    <button class="to ${cqGone(m) ? 'gone' : ''}" data-act="cqto" data-v="${k}" ${tip(cqGone(m) ? cqWhy(m) + ': silent until they are there' : `Where ${m.n}’s headphones are plugged in`)}>${cqOuts(m.out)}${cqGone(m) ? ' · not there' : ' ▾'}</button>
    <div class="cql own" data-cq="${k}:" ${tip(`How loud the whole mix is: ${dbText(m.vol)} dB`)}><u><i style="width:${dbToPos(m.vol) * 100}%"></i><s style="left:${dbToPos(m.vol) * 100}%"></s></u><b>${dbText(m.vol)}</b></div>
    <div class="bt"><button class="sbt ${CQ.hear === k ? 'hear' : ''}" data-act="cqhear" data-v="${k}" ${tip(CQ.hear === k ? 'Back to the main mix' : `Hear on your own monitors what ${m.n} hears`)}>${CQ.hear === k ? 'Listening' : 'Listen'}</button><button class="sbt ${m.mute ? 'mu' : ''}" data-act="cqmute" data-v="${k}" ${tip('Silence this mix')}>Mute</button></div></div>`).join('');
  return `<div class="cqw" style="--cols:158px 128px ${'172px '.repeat(M.length)}1fr"><div class="cqg"><div class="cqh"></div><div class="cqh"><span class="nm">Main mix</span><span class="to">Outputs 1–2</span></div>${head}<div class="cqadd">${sbt('+ Add a mix', false, 'cqadd', '', tip('A new mix starts as the main mix'))}</div></div>
    <div class="cqb">${rows.map(t => `<div class="cqg"><div class="cqn ${t.parent ? 'ch' : ''}" style="--c:${tcol(t)}"><i></i><span>${esc(t.name)}</span>${t.kind === 'folder' ? `<button data-act="cqopen" data-v="${t.id}" ${tip('The tracks inside: add more of one')}>${ic(CQ.open.has(t.id) ? 'fdown' : 'right', 's12')}</button>` : ''}</div>${cqCell(-1, t)}${M.map((m, k) => cqCell(k, t)).join('')}</div>`).join('')}</div>
    <div class="cqf">${M.length ? 'Grey follows the main mix. A level you move here is that mix’s own, and the main mix stays as it is.' : 'Add a mix for each musician. It starts as the main mix, on the next free outputs.'}</div></div>`;
}
const cqDraw = () => { const el = win.querySelector('.owin[data-ow="cues"] .ob'); if (!el) return; const top = el.querySelector('.cqb').scrollTop; el.innerHTML = cqWindow(); el.querySelector('.cqb').scrollTop = top; };
const cqAt = v => { const [k, id] = v.split(':'); return { k: +k, m: CQ.mixes[+k], id }; };
Object.assign(ACT2, {
  cqwin: () => { S.wopen.cues = !S.wopen.cues; closeFloats(); render(); },
  cqopen: v => { CQ.open.has(v) ? CQ.open.delete(v) : CQ.open.add(v); render(); },
  cqoff: v => { const { m, id } = cqAt(v); if (byId(id).parent) delete m.own[id]; else if (m.off[id]) delete m.off[id]; else m.off[id] = true; S.msg = m.off[id] ? `${byId(id).name} is out of ${m.n}’s mix` : ''; render(); },
  cqmute: v => { const m = CQ.mixes[+v]; m.mute = !m.mute; render(); },
  cqhear: v => { CQ.hear = CQ.hear === +v ? null : +v; S.msg = CQ.hear == null ? 'You hear the main mix' : `You hear ${CQ.mixes[+v].n}’s mix; the others hear what they heard`; render(); },
  cqto: (v, t, el) => asMenu(el, [...Array.from({ length: Math.floor(cqDev().ch / 2) }, (_, i) => 2 * i + 1).map(o => { const by = CQ.mixes.find((x, k) => x.out === o && k !== +v); return { n: cqOuts(o), k: (o === 1 ? 'the main mix' : by ? by.n : '') + (CQ.mixes[+v].out === o ? ' ✓' : ''), act: 'cqset', v: `${v}:${o}` }; }),
    '-', { h: 'To try it here' }, { n: AS.plugged ? 'Unplug the Helix' : 'Plug the Helix in', act: 'cqplug' }]),
  cqset: v => { const [k, o] = v.split(':'); closeFloats(); CQ.mixes[+k].out = +o; render(); },
  cqplug: () => { closeFloats(); AS.plugged = !AS.plugged; S.msg = cqAnyGone() ? cqSay() : ''; render(); },
  cqadd: () => { if (CQ.mixes.length >= 4) return; let o = 3; while (CQ.mixes.some(m => m.out === o)) o += 2; CQ.mixes.push({ n: ['Singer', 'Keys', 'Bassist', 'Producer'].find(n => !CQ.mixes.some(m => m.n === n)), out: o, vol: 0, mute: false, own: {}, off: {} }); CQ.edit = CQ.mixes.length - 1; S.msg = 'A new mix is the main mix until you move something'; render(); },
  cqcopy: v => { closeFloats(); const m = CQ.mixes[+v]; ACT2.cqadd(); const c = CQ.mixes[CQ.mixes.length - 1]; if (c !== m) Object.assign(c, { own: { ...m.own }, off: { ...m.off }, vol: m.vol }); render(); },
  cqreset: v => { closeFloats(); Object.assign(CQ.mixes[+v], { own: {}, off: {} }); render(); },
  cqdel: v => { closeFloats(); CQ.mixes.splice(+v, 1); CQ.hear = null; render(); },
  cqname: v => { closeFloats(); CQ.edit = +v; render(); },
});
const drawWindowsBeforeCq = drawWindows;
drawWindows = () => { drawWindowsBeforeCq(); if (!S.wopen.cues) return; S.task.cues = S.task.cues || { x: 330, y: 96 }; owin('cues', 'Headphone mixes', S.task.cues, 158 + 128 + Math.max(1, CQ.mixes.length) * 172 + 112, 436, cqWindow(), 'task'); // eslint-disable-line no-func-assign
  const i = win.querySelector('.cqh input'); if (i) setTimeout(() => { i.focus(); i.select(); }); };
const pinnedBeforeCq = pinnedHTML;
const cqTip = () => tip(CQ.hear != null ? `You hear ${CQ.mixes[CQ.hear].n}’s mix` : cqAnyGone() ? cqSay() : 'What each musician hears', '', 'view.headphone_mixes'), cqLook = () => CQ.hear != null ? 'cqhear' : cqAnyGone() ? 'cqgone' : '';
pinnedHTML = () => pinnedBeforeCq().replace(/(data-v="swap"[^>]*>Swap<\/button>)/, `$1<button class="word ${cqLook()}" data-act="cqwin" ${cqTip()}>Phones</button>`); // eslint-disable-line no-func-assign
const monitorBeforeCq = monitorStrip;
monitorStrip = () => monitorBeforeCq().replace('<div class="slot add"', `<button class="sbt ${cqLook()}" data-act="cqwin" ${cqTip()}>Phones</button><div class="slot add"`); // eslint-disable-line no-func-assign
{ // a level dragged, as every level block; a double click goes back to the main mix's
  let d = null, last = { t: 0, v: '' };
  const put = db => { const { k, m, id } = cqAt(d.v); if (k < 0) byId(id).vol = db; else if (!id) m.vol = db; else { delete m.off[id]; m.own[id] = db; } };
  win.addEventListener('pointerdown', e => { const c = e.target.closest && e.target.closest('.cql'); if (!c || e.button) return; e.stopPropagation(); e.preventDefault();
    const v = c.dataset.cq, { k, m, id } = cqAt(v), now = performance.now();
    if (last.v === v && now - last.t < 350) { last.t = 0; d = null; if (k < 0) byId(id).vol = 0; else if (!id) m.vol = 0; else { delete m.own[id]; S.msg = byId(id).parent ? '' : `${byId(id).name} is as in the main mix again`; } return render(); }
    last = { t: now, v }; const from = k < 0 ? byId(id).vol : id ? cqVal(m, byId(id)) : m.vol;
    d = { v, x: e.clientX, w: c.firstChild.getBoundingClientRect().width, p: dbToPos(from), moved: false }; }, true);
  window.addEventListener('pointermove', e => { if (!d) return; const dx = e.clientX - d.x; if (!d.moved && Math.abs(dx) < 3) return; d.moved = true;
    put(Math.round(posToDb(clamp(d.p + dx / d.w * (e.shiftKey ? .1 : 1), 0, 1)) * 10) / 10); cqDraw(); });
  window.addEventListener('pointerup', () => { if (d && d.moved) render(); d = null; });
  win.addEventListener('dblclick', e => { const h = e.target.closest && e.target.closest('.cqh .nm'), c = h && h.closest('[data-cqm]'); if (c) ACT2.cqname(c.dataset.cqm); });
  const named = e => { if (!e.target.matches || !e.target.matches('.cqh input') || CQ.edit == null) return; const m = CQ.mixes[CQ.edit]; if (m && e.target.value.trim()) m.n = e.target.value.trim(); CQ.edit = null; render(); };
  win.addEventListener('focusout', named);
  win.addEventListener('keydown', e => { if (e.target.matches && e.target.matches('.cqh input')) { e.stopPropagation(); if (e.key === 'Enter') named(e); if (e.key === 'Escape') { CQ.edit = null; render(); } } }, true);
  const more = (c, x, y) => { const w = win.getBoundingClientRect(), z = w.width / win.offsetWidth || 1, k = c.dataset.cqm; menu((x - w.left) / z, (y - w.top) / z, [{ h: CQ.mixes[+k].n }, { n: 'Rename', act: 'cqname', v: k }, { n: 'Duplicate', act: 'cqcopy', v: k }, { n: 'Every level as in the main mix', act: 'cqreset', v: k }, '-', { n: 'Remove', act: 'cqdel', v: k }]); const m = [...win.querySelectorAll('.menu')].pop(); if (m) m.style.zIndex = 60; };
  win.addEventListener('contextmenu', e => { const c = e.target.closest && e.target.closest('[data-cqm]'); if (!c) return; e.preventDefault(); e.stopImmediatePropagation(); more(c, e.clientX, e.clientY); }, true);
}
{ const resetWas = resetExtras; resetExtras = () => { resetWas(); Object.assign(CQ, CQ0()); S.wopen.cues = false; S.task.cues = null; }; } // eslint-disable-line no-func-assign
const cqDemo = (o, wopen = true) => { calm(); AS.out = 'helix'; S.lower = false; S.wopen.cues = wopen; Object.assign(CQ, { mixes: cqTwo() }, o); S.msg = 'Phones, in the monitor’s row, opens the headphone mixes'; };
Object.assign(DEMOS, {
  cues: () => cqDemo({}),
  cuesgone: () => { cqDemo({}); AS.plugged = false; S.msg = cqSay(); },
  cueshear: () => { cqDemo({ hear: 0 }); S.msg = 'You hear Drummer’s mix; the others hear what they heard'; },
  cuesnew: () => cqDemo({ mixes: [] }),
});
