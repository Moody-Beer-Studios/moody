// The mock of the window, 2 of 12: the top bar, the headers, the lanes' first canvas.
'use strict';

// ---------- top bar ----------
const TOOLS = [['select', 'Select', 'select'], ['range', 'Range', 'range'], ['split', 'Split', 'split'], ['glue', 'Glue', 'glue'], ['erase', 'Erase', 'erase'], ['mute', 'Mute', 'mutetool'], ['draw', 'Draw', 'draw'], ['stretch', 'Stretch', 'stretch'], ['listen', 'Listen', 'listen']];
function posText() {
  const bar = Math.floor(S.pos) + 1, fr = S.pos - Math.floor(S.pos), beat = Math.floor(fr * 4) + 1, tick = Math.floor(((fr * 4) % 1) * 960 + 1e-6); // a typed 959 comes back 959, not 958
  const secs = S.pos * 4 * 60 / S.bpm, h = Math.floor(secs / 3600), m = Math.floor(secs / 60) % 60, s = secs - Math.floor(secs / 60) * 60;
  // every part keeps its places (bar 4, beat 1, ticks 3; time to 9:59:59.999), right-aligned, so the dots never move
  return { bars: `${String(bar).padStart(4, ' ')}. ${beat}. ${String(tick).padStart(3, '0')}`, time: ((h ? `${h}:${String(m).padStart(2, '0')}` : `${m}`) + `:${s.toFixed(3).padStart(6, '0')}`).padStart(11, ' ') };
}
// a typed position: "19", "19 2", "19.2.480" as bars; "34.5", "0:34", "1:02:34.016" as time
function parsePos(txt, bars) {
  const t = txt.trim(); if (!t) return null;
  if (bars) { const n = t.split(/[\s.:]+/).map(Number); if (n.some(isNaN) || n[0] < 1) return null;
    return (n[0] - 1) + ((n[1] || 1) - 1) / 4 + (n[2] || 0) / 960 / 4; }
  const n = t.split(':').map(Number); if (n.some(isNaN)) return null;
  const secs = n.reduce((a, x) => a * 60 + x, 0); return secs * S.bpm / 240;
}
function editPos(col) { // a double click turns the value into a field holding it, all selected
  const bars = !!col.querySelector('#lcdBars'), span = col.querySelector(bars ? '#lcdBars' : '#lcdTime');
  const inp = document.createElement('input'); inp.className = span.className; inp.value = span.textContent.trim(); span.replaceWith(inp); inp.focus(); inp.select();
  let done = false;
  const finish = ok => { if (done) return; done = true;
    const v = ok ? parsePos(inp.value, bars) : null;
    if (v != null) { S.pos = Math.max(0, v); S.msg = `Playhead to ${bars ? 'bar ' + inp.value.trim() : inp.value.trim()}`; }
    else if (ok) S.msg = `“${inp.value.trim()}” is not a ${bars ? 'bar and beat' : 'time'}`;
    render(); focusWin(); };
  inp.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Enter') finish(true); if (e.key === 'Escape') finish(false); });
  inp.addEventListener('blur', () => finish(true));
}
function topPiece(id) {
  switch (id) {
    case 'tools': return `<div class="grp seg" data-piece="tools">${TOOLS.map(([k, n, i], ix) => `<button class="b ${S.tool === k ? 'on' : ''}" ${k === 'listen' ? 'aria-disabled="true"' : ''} data-act="tool" data-v="${k}" ${tip(n + ' tool', String(ix + 1), 'tool.' + k)}>${ic(i)}</button>`).join('')}</div>`;
    case 'undo': return `<div class="grp"><button class="b" data-act="toast" data-v="Undo: Pan Guitar Left" ${tip('Undo', '⌘Z', 'edit.undo')}>${ic('undo')}</button><button class="b" data-act="toast" data-v="Nothing to redo" ${tip('Redo', '⇧⌘Z', 'edit.redo')}>${ic('redo')}</button></div>`;
    case 'transport': return `<div class="grp" data-piece="transport">
      <button class="b" data-act="prevsec" ${tip('Previous section', '⌥[', 'cursor.previous_section')}>${ic('prev')}</button>
      <button class="b" data-act="nextsec" ${tip('Next section', '⌥]', 'cursor.next_section')}>${ic('next')}</button>
      <button class="b" data-act="stop" ${tip('Stop — again to go to the start', 'Enter', 'transport.stop_and_return')}>${ic('stop')}</button>
      <button class="b ${S.playing ? 'playing' : ''}" data-act="play" id="playBtn" ${tip(S.playing ? 'Stop and return' : 'Play', 'Space', 'transport.toggle_play')}>${ic('play')}</button>
      <button class="b rec ${S.recording ? 'on' : ''}" data-act="record" ${tip('Record — outlined while a range is selected', 'R', 'transport.toggle_record')}>${ic('record')}</button></div>`;
    case 'loop': return `<div class="grp">
      <button class="b ${S.loop ? 'on' : ''}" data-act="loop" ${tip('Loop', 'L', 'transport.toggle_loop')}>${ic('loop')}</button>
      <button class="b ${S.preroll ? 'on' : ''}" data-act="preroll" ${tip('Pre-roll: 2 bars before a recording that starts from a standstill', '', 'transport.toggle_pre_roll')}>${ic('preroll')}</button></div>`;
    case 'position': { const p = posText(); const a = S.primaryBars ? ['big', 'small'] : ['small', 'big'];
      return `<div class="lcd" data-piece="position"><div class="col" data-act="swap" ${tip('Bar, beat and tick (960 a beat) — click to put first, double click to type', '', 'view.toggle_position_format')}><span class="lbl">bar</span><span class="${a[0]}" id="lcdBars">${p.bars}</span></div><div class="col" data-act="swap" ${tip('Time — click to put first, double click to type', '', 'view.toggle_position_format')}><span class="lbl">time</span><span class="${a[1]}" id="lcdTime">${p.time}</span></div></div>`; }
    case 'tempo': return `<div class="grp"><div class="field" data-act="tap" data-lane="tempo" ${tip('Tempo — press to tap; typed in the Tempo lane', '', 'tempo.tap')}><span class="lbl">bpm</span><span class="v" id="bpm">${S.bpm}</span></div><div class="field" data-lane="signature" ${tip('Signature at the playhead — double click to type', '', 'tempo.set_signature')}><span class="lbl">sig</span><span class="v" id="sig">${sigAt(S.pos)}</span></div></div>`;
    case 'key': return `<div class="field" ${tip('Key', '', 'key.set')}><span class="lbl">key</span><span class="v">E min</span></div>`;
    case 'click': return `<button class="b ${S.click ? 'on' : ''}" data-act="click" ${tip('Click — right click for its bars', 'C', 'click.toggle')}>${ic('click')}</button>`;
    case 'marker': return `<button class="b" data-act="toast" data-v="Marker added at bar ${Math.floor(S.pos) + 1}" ${tip('Add marker', '⌥M', 'marker.add')}>${ic('marker')}</button>`;
    case 'snap': return `<button class="b ${S.snapOn ? 'on' : ''}" data-act="snap" ${tip('Snap — the grid follows the zoom; ⌘ does the opposite while dragging', 'N', 'snap.toggle')}>${ic('snap')}<span style="font:500 11px var(--f-mono)">${S.snap}</span></button>`;
    case 'load': return `<div class="grp" ${tip('DSP load', '', '')}><span class="loadbar"><i id="loadbar" style="width:21%"></i></span></div>`;
    case 'left_zone': return `<div class="grp" data-piece="left_zone">
      <button class="b ${S.left === 'inspector' ? 'on' : ''}" data-act="left" data-v="inspector" ${tip('Inspector', 'I', 'view.toggle_inspector')}>${ic('inspector')}</button>
      <button class="b ${S.left === 'tracks' ? 'on' : ''}" data-act="left" data-v="tracks" ${tip('Track list', '⌃T', 'view.toggle_track_list')}>${ic('tracks')}</button></div>`;
    case 'arrangement': return arrChip();
    case 'comments': { const n = CM.filter(c => c.unread && !c.done).length; return `<button class="b cbtn ${S.cshow === false ? '' : 'on'}" data-act="ctoggle" ${tip((S.cshow === false ? 'Show' : 'Hide') + ' comments — every pin and the Comments lane' + (n ? `; ${n} new` : ''), '', 'view.toggle_comments')}>${ic('comment')}${n ? '<i class="cnewdot"></i>' : ''}</button>`; }
    case 'search': return `<button class="b" data-act="openpal" data-v="" ${tip('Palette — search every action', '⌘K', 'palette.open')}>${ic('search')}</button>`; // a button, not a field: typing happens in the palette
  }
  return '';
}
function renderTop() {
  const z = k => S.top[k].filter(p => p.on).map(p => topPiece(p.id)).join('');
  return `<div class="topbar" data-zone="top"><div class="zone">${z('left')}</div><div class="zone">${z('centre')}</div><div class="zone r">${z('right')}</div></div>`;
}

// ---------- headers ----------
function hdrPiece(t, id) {
  const empty = `<span class="tb empty"></span>`;
  switch (id) {
    case 'number': return `<span class="num">${T.indexOf(t) + 1}</span>`;
    case 'kind': return `<span class="kicon" ${tip(t.kind === 'folder' ? 'Folder' : t.kind === 'midi' ? 'MIDI' : 'Audio')}>${ic(t.kind === 'folder' ? 'folder' : t.kind === 'midi' ? 'midi' : t.kind === 'click' ? 'click' : 'wave', 's12')}</span>`;
    case 'as_one': return t.kind === 'folder' ? `<button class="tb tgrp ${t.group ? 'on' : ''}" style="--gc:${tcol(t)}" data-tg="group" data-t="${t.id}" ${tip('Edit the folder’s tracks as one', '', 'track.toggle_edit_as_one')}>${ic('group', 's12')}</button>` : '';
    case 'mute': return `<button class="tb m ${t.mute ? 'on' : ''}" data-tg="mute" data-t="${t.id}" ${tip('Mute — swipe for more', '', 'track.toggle_mute')}>M</button>`;
    case 'solo': return `<button class="tb s ${t.solo ? 'on' : ''}" data-tg="solo" data-t="${t.id}" ${tip('Solo — swipe for more, ⌘-click solos this one alone', '', 'track.toggle_solo')}>S</button>`;
    case 'arm': return t.kind === 'click' ? empty : `<button class="tb r ${t.arm ? 'on' : ''}" data-tg="arm" data-t="${t.id}" ${tip('Arm for recording', '', 'track.toggle_arm')}>R</button>`;
    case 'monitor': return t.kind === 'click' ? empty : `<button class="tb mon ${t.mon ? 'on' : ''}" data-tg="mon" data-t="${t.id}" ${tip('Input monitoring', '', 'track.toggle_monitoring')}>${ic('monitor', 's12')}</button>`;
    case 'input': return t.kind === 'click' || t.kind === 'folder' || !t.input ? `<span class="chip" style="visibility:hidden">in 1</span>` : `<button class="chip ${t.arm ? '' : 'q'}" data-act="toast" data-v="Chooses the input of ${esc(t.name)}" ${tip('Input', '', 'track.set_input')}>${esc(t.input)}</button>`;
    case 'instrument': return t.inst ? `<button class="tb inst" data-act="plug" data-t="${t.id}" data-v="inst" ${tip('Open ' + t.inst, '', 'track.open_instrument')}>${ic('instrument', 's12')}</button>` : empty;
    case 'fx': return t.kind === 'click' ? `<span class="chip" style="visibility:hidden">${ic('fx', 's12')}<span>0</span></span>` : `<button class="chip ${t.fx.length ? '' : 'quiet q'}" data-act="fxpop" data-t="${t.id}" ${tip('Fx chain — click to open', '', '')}>${ic('fx', 's12')}<span>${t.fx.length || '+'}</span></button>`;
    case 'volume': return `<span class="minibar vol" data-drag="hvol" data-t="${t.id}" ${tip('Volume — drag sideways, ⇧ finer, double click for 0 dB', '', 'track.set_gain')}><i data-vol-bar="${t.id}" style="width:${dbToPos(t.vol) * 40}px"></i><b data-vol-text="${t.id}">${dbText(t.vol)}</b></span>`;
    case 'pan': return knobHTML(t.id, t.pan, true);
    case 'freeze': return t.kind === 'click' ? empty : `<button class="tb frz ${t.frozen ? 'on' : 'q'}" data-tg="frozen" data-t="${t.id}" ${tip('Freeze', '', 'track.freeze')}>${ic('freeze', 's12')}</button>`;
    case 'format': return `<button class="tb q" data-tg="fmt" data-t="${t.id}" ${tip(t.fmt === 'mono' ? 'Mono — click for stereo' : 'Stereo — click for mono', '', 'track.set_format')}>${ic(t.fmt, 's12')}</button>`;
    case 'automation': return t.auto ? `<button class="chip" data-act="auto" data-t="${t.id}" ${tip('Automation mode', '', 'automation.set_mode')}>${t.auto}</button>` : `<span class="chip" style="visibility:hidden">touch</span>`;
    case 'output': { const o = t.out === 'master' ? 'Master' : byId(t.out).name; return `<button class="chip q" data-act="toast" data-v="Chooses where ${esc(t.name)} goes" ${tip('Output', '', 'track.set_output')}>→ <span>${esc(o)}</span></button>`; }
    case 'sends': return t.sends.length ? `<button class="chip q" data-act="fxpop" data-t="${t.id}" ${tip('Sends', '', '')}>${ic('path', 's12')}<span>${t.sends.length}</span></button>` : `<span class="chip" style="visibility:hidden">${ic('path', 's12')}<span>0</span></span>`;
  }
  return '';
}
// a pan knob: a 270° groove, lit from the top to where the track stands, and a pointer
function knobInner(p) {
  const r = 7, pt = (deg, rr) => { const a = deg * Math.PI / 180; return [(10 + rr * Math.sin(a)).toFixed(2), (10 - rr * Math.cos(a)).toFixed(2)]; };
  const a = p / 100 * 135, [sx, sy] = pt(-135, r), [ex, ey] = pt(135, r), [vx, vy] = pt(a, r), [px, py] = pt(a, 6.5), [qx, qy] = pt(a, 2.5);
  const lit = Math.abs(p) < 1 ? '' : `<path class="kv" d="M10 3 A${r} ${r} 0 0 ${a > 0 ? 1 : 0} ${vx} ${vy}" fill="none" stroke-width="2" stroke-linecap="round"/>`;
  return `<path class="kt" d="M${sx} ${sy} A${r} ${r} 0 1 1 ${ex} ${ey}" fill="none" stroke-width="2" stroke-linecap="round"/>${lit}<path class="kp" d="M${qx} ${qy} L${px} ${py}" stroke-width="1.6" stroke-linecap="round"/>`;
}
const knobHTML = (id, p, quiet) => `<span class="knob ${quiet && Math.abs(p) < 1 ? 'q' : ''}" data-drag="${quiet ? 'hpan' : 'pan'}" data-t="${id}" ${tip('Pan — drag up or right, ⇧ finer, double click to centre', '', 'track.set_pan')}><svg viewBox="1.5 1.5 17 17" data-knob="${id}">${knobInner(p)}</svg><b data-pan-text="${id}">${panText(p)}</b></span>`;
function headerHTML(t, h, top, preview) {
  const first = S.header.first.filter(p => p.on).map(p => p.id), second = S.header.second.filter(p => p.on).map(p => p.id);
  const twoLines = h >= 46 && second.length;
  const lead = (first.includes('number') ? hdrPiece(t, 'number') : '') + (first.includes('kind') ? hdrPiece(t, 'kind') : '');
  const fold = t.kind === 'folder' ? `<button class="fold" data-act="fold" data-t="${t.id}" ${tip(t.open ? 'Fold' : 'Unfold')}>${ic(t.open ? 'fdown' : 'right', 's12')}</button>` : (t.parent ? '' : '<span style="width:4px"></span>');
  const btns = first.filter(id => id !== 'number' && id !== 'kind').map(id => hdrPiece(t, id)).join('');
  return `<div class="hdr ${S.sel.has(t.id) && !preview ? 'sel' : ''} ${t.parent ? 'child' : ''}" data-zone="header" data-t="${t.id}" style="top:${top}px;height:${h}px">
    <span class="bar" style="background:${tcol(t)}"></span>${t.parent && byId(t.parent).group ? `<span class="gline" style="background:${tcol(byId(t.parent))}"></span>` : ''}
    <div class="ln">${lead}${fold}<span class="name">${esc(t.name)}</span>${cmTrackPins(t)}${btns}</div>
    ${twoLines ? `<div class="ln ln2">${second.map(id => `<span class="pw" data-p="${id}">${hdrPiece(t, id)}</span>`).join('')}${takesButton(t)}</div>` : ''}
    <span class="hmeter"><i><b data-ml="${t.id}"></b></i><i><b data-mr="${t.id}"></b></i></span></div>`;
}
// What gives way when a line is full goes by each piece's own rank, not by its place.
const GIVE_WAY = ['sends', 'output', 'volume', 'format', 'pan', 'input', 'fx', 'instrument', 'freeze', 'automation'];
function fitLines(root) {
  root.querySelectorAll('.ln2').forEach(ln => {
    const pieces = [...ln.querySelectorAll('.pw')]; pieces.forEach(c => c.style.display = '');
    const takes = ln.querySelector('.lanes'); const end = () => (takes ? takes.offsetLeft - 4 : ln.clientWidth);
    const over = () => pieces.some(c => c.style.display !== 'none' && c.offsetLeft + c.offsetWidth > end());
    for (const id of GIVE_WAY) { if (!over()) break; pieces.filter(c => c.dataset.p === id).forEach(c => c.style.display = 'none'); }
  });
}

// ---------- lanes (canvas) ----------
function rng(seed) { let s = seed >>> 0; return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }; }
const mk = (a, b, label, seed, o = {}) => ({ a, b, label, seed, fi: 0, fo: 0, gain: 0, ...o });
const ITEMS = {
  gl: [mk(2, 18.5, 'Guitar Left 2026-11-17 21.19.08', 1, { fi: .5 }), mk(18, 26, 'Guitar Left', 2, { fo: 1 })],
  drums: Array.from({ length: 13 }, (_, i) => mk(i * 2, i * 2 + 2, 'MIDI', 20 + i)),
  bass: [mk(2, 10, 'Bass riff', 40), mk(10, 18, 'Bass riff', 40), mk(18, 26, 'Riffage bass', 41)],
  vox: [mk(8, 18, 'Vocal take 3', 6, { fi: .25, fo: .75, gain: 1.5, warp: [3, 6.5], ratio: 1.02, gate: true }), mk(20, 26, 'Vocal', 7, { offline: true, gate: true })],
};
const col = name => getComputedStyle(win).getPropertyValue(name).trim();
function placePlayhead() {
  const ph = win.querySelector('.playhead'); if (!ph) return;
  const hw = parseInt(getComputedStyle(win).getPropertyValue('--hw'));
  const xx = hw + (S.pos - S.viewStart) * PXB; ph.style.left = xx + 'px'; ph.classList.toggle('rec', S.recording);
  const w = win.querySelector('.rows').clientWidth; ph.hidden = xx < hw || xx > w;
}

function globalsHTML() {
  const shown = GLANES.filter(([k]) => S.glanes[k]), off = GLANES.length - shown.length;
  const rows = [22, ...shown.map(l => l[2])];
  return `<div class="globals" data-zone="globals" style="height:${rows.reduce((a, b) => a + b, 0) + 1}px"><div class="gl" style="grid-template-rows:${rows.map(r => r + 'px').join(' ')}">
    <div>${off ? `<span class="ghid" data-act="glanemenu" ${tip(off + ' global lane' + (off > 1 ? 's' : '') + ' hidden — click to choose', '⌃G', 'view.toggle_lane')}>${off} hidden ▾</span>` : ''}</div>
    ${shown.map(([k, n]) => `<div><span>${n}</span><button class="geye" data-act="glane" data-v="${k}" ${tip('Hide the ' + n + ' lane', '', 'view.toggle_lane')}>${ic('eye', 's12')}</button></div>`).join('')}</div><canvas id="globals" data-act="ruler"></canvas></div>`;
}
