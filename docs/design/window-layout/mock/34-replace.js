// The mock of the window, 34: replacing an fx where it stands (proposal, #replace). A right click on an fx's line (the
// header's fx list, the inspector, a mixer strip's slot) has Replace…, and the name in an fx window's bar opens the same
// choice: the palette lists what Add fx lists, the one in place marked, and the choice takes its place in the chain.
'use strict';

document.head.insertAdjacentHTML('beforeend', `<style>
.plugwin .pt .t.rp { flex: 0 0 auto; margin-right: auto; cursor: pointer; border-radius: 4px; padding: 1px 4px; margin-left: 0; display: inline-flex; align-items: center; gap: 3px; }
.plugwin .pt .t.rp:hover { background: var(--btn); }
.plugwin .pt .t.rp svg { opacity: .55; }
.plugwin .pt .chip { flex: 0 1 auto; min-width: 0; overflow: hidden; white-space: nowrap; }
.plugwin .rpnone { padding: 18px 12px; color: var(--faint); font-size: 11px; }
</style>`);

const RP_INSTRUMENTS = [['Piano', 'built-in'], ['Drum machine', 'built-in'], ['Sampler', 'built-in'], ['Modular', 'built-in'], ['EZdrummer 3', 'Toontrack'], ['Surge XT', 'Surge Synth Team']];
const rpEffects = () => CMDS.find(c => c.id === 'fx.add').choose().filter(([n]) => !RP_INSTRUMENTS.some(([i]) => i === n));
const rpName = (t, v) => v === 'inst' ? t.inst : t.fx[+v].n;

// The palette asks what goes in its place: the same list as Add fx (instruments for an instrument), the one there marked.
function rpOpen(tid, v) {
  const t = byId(tid), was = rpName(t, v), list = v === 'inst' ? RP_INSTRUMENTS : rpEffects();
  closeFloats(); hideTip(); S.about = null;
  S.pal = { mode: 'choose', q: '', hi: Math.max(0, list.findIndex(([n]) => n === was)), cmd: {
    n: `Replace ${was} on ${t.name} with`,
    choose: () => list.map(([n, note]) => [n, n === was ? 'in its place now' : note]),
    pick: n => rpDo(tid, v, n, list.find(([m]) => m === n)[1]),
  } };
  drawPal();
}
function rpDo(tid, v, n, note) {
  const t = byId(tid), was = rpName(t, v);
  if (n === was) return setMsg(`${was} stays: it is already there`);
  if (v === 'inst') t.inst = n; else { const f = t.fx[+v]; f.n = n; f.plug = note !== 'built-in'; }
  S.detail = null; S.msg = `Replaced ${was} with ${n} on ${t.name}, in its place and ${v !== 'inst' && !t.fx[+v].on ? 'still bypassed' : 'on'}: one undo step, ⌘Z brings ${was} back`;
  render(); toast(`${was} → ${n}`);
}

// A right click on an fx's line, wherever a chain is listed: its menu gains Replace…
win.addEventListener('contextmenu', e => {
  const line = e.target.closest('.irow[data-act="plug"], .slot[data-act="plug"], .slot[data-act="params"]');
  if (!line || !line.dataset.t || line.dataset.v === undefined) return;
  e.preventDefault(); e.stopImmediatePropagation(); hideTip();
  const wr = win.getBoundingClientRect(), x = e.clientX - wr.left, y = e.clientY - wr.top, tid = line.dataset.t, v = line.dataset.v, t = byId(tid);
  const inst = v === 'inst', f = inst ? null : t.fx[+v];
  menu(x, y, [{ h: `${rpName(t, v)} · ${t.name}` }, { n: 'Open its window', act: 'plug', t: tid, v },
    { n: inst ? 'Replace instrument…' : 'Replace…', act: 'rpopen', t: tid, v }, '-',
    ...(inst ? [] : [{ n: f.on ? 'Bypass' : 'Turn on', act: 'bypass', t: tid, v }, '-']), { n: 'Remove', act: 'rmfx', t: tid, v }]);
}, true);
ACT2.rpopen = (v, tid) => setTimeout(() => rpOpen(tid, v), 0); // after the click has given the window its focus back

// An fx window's bar: its name is a button that opens the same choice; the window stays and shows what took its place.
const drawPlugWinBeforeRp = drawPlugWin;
drawPlugWin = p => { drawPlugWinBeforeRp(p); // eslint-disable-line no-func-assign
  const w = [...win.querySelectorAll('.plugwin')].find(d => d.dataset.pw === p.key), name = w && w.querySelector('.pt .t'); if (!name) return;
  name.classList.add('rp'); name.dataset.act = 'rpopen'; name.dataset.t = p.t; name.dataset.v = p.v; name.insertAdjacentHTML('beforeend', ic('down', 's12'));
  name.setAttribute('data-tip', 'Replace with another fx, in its place||fx.replace'); };

// A built-in this mock draws no panel for still shows that the window kept its place.
const builtinInnerBeforeRp = builtinInner;
builtinInner = (t, i) => builtinInnerBeforeRp(t, i) || `<div class="rpnone">${esc(t.fx[i].n)}: its panel, at its defaults</div>`; // eslint-disable-line no-func-assign

function rpReset() { const v = byId('vox'); v.fx = [{ n: 'EQ', on: true }, { n: 'Compressor', on: true }, { n: 'Delay', on: false }]; byId('drums').inst = 'EZdrummer 3'; }
Object.assign(DEMOS, {
  replacemenu: () => { rpReset(); calm(); S.sel = new Set(['vox']); S.pathSel = new Set(['vox']); S.plugwins = []; S.detail = null;
    setTimeout(() => { const chip = win.querySelector('.hdr[data-t="vox"] [data-act="fxpop"]'); if (!chip) return; fxPop('vox', chip);
      const line = win.querySelector('.pop .irow[data-act="plug"][data-v="2"]'); if (!line) return; const r = line.getBoundingClientRect();
      line.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + 60, clientY: r.top + r.height / 2 })); }, 0);
    S.msg = 'A right click on Delay in Vocal’s fx list: Replace… puts another fx in its place'; },
  replacechoose: () => { rpReset(); calm(); S.sel = new Set(['vox']); S.pathSel = new Set(['vox']); S.plugwins = []; S.detail = null; setTimeout(() => { rpOpen('vox', 2); fillPal(); }, 0);
    S.msg = 'The palette asks what takes Delay’s place: type to narrow, Enter replaces it'; },
  replacewin: () => { rpReset(); calm(); S.sel = new Set(['vox']); S.pathSel = new Set(['vox']); S.plugwins = []; S.detail = null; openPlug('vox', 1);
    S.msg = 'The Compressor’s window: a click on its name replaces it, and the window stays, showing what took its place'; },
  replaceinst: () => { rpReset(); calm(); S.sel = new Set(['drums']); S.pathSel = new Set(['drums']); S.plugwins = []; S.detail = null; setTimeout(() => rpOpen('drums', 'inst'), 0);
    S.msg = 'An instrument is replaced by an instrument: the notes and the drum map stay'; },
});
