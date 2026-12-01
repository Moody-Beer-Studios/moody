// The mock of the window, 18: Send feedback and the crash report (proposal, #feedback): one window, from
// the Help menu or opened by Moody itself after a crash, that shows what will be sent before it goes.
'use strict';

// What the window would send, line by line: the person reads it before pressing Send.
const FB_LOG = 400;
function fbSent() {
  const F = S.fb, out = [`Moody 0.1.0 (3f2a9c1e04) · macOS 15.1 (arm64)`, `Kind: ${F.crash ? 'a crash' : FB_KINDS.find(k => k[0] === F.kind)[1].toLowerCase()}`];
  if (F.crash) out.push(`What went wrong: ${F.crash}`, 'Its backtrace: 23 lines of functions, no values');
  if (F.text.trim()) out.push(`Your words: ${F.text.trim().length} characters`);
  if (F.mail.trim()) out.push(`Your email: ${F.mail.trim()}`);
  if (F.log) out.push(`The log of ${F.crash ? 'that' : 'this'} run: the last ${FB_LOG} lines, the home folder written ~`);
  if (F.shot && !F.crash) out.push('A picture of the window, 1440 × 900');
  out.push('Not sent: the project, its audio, the computer’s name, your name');
  return out;
}
const FB_KINDS = [['wrong', 'Something went wrong'], ['idea', 'An idea'], ['other', 'Something else']];
function feedbackHTML() {
  const F = S.fb, can = F.crash || F.text.trim();
  const check = (k, on, n, sub) => `<label class="fb-check" data-act="fbcheck" data-v="${k}"><span class="box ${on ? 'on' : ''}">${on ? '✓' : ''}</span><span><b>${n}</b><small>${sub}</small></span></label>`;
  const head = F.crash
    ? `<div class="ahd"><div class="t">Moody quit unexpectedly<span class="mono">0.1.0</span></div></div>
       <div class="fb-crash"><span class="what">${esc(F.crash)}</span><span class="when">Yesterday at 21:14 · Idea 2026-11-17 21.06.10 · 2 changes were recovered</span></div>`
    : `<div class="ahd"><div class="t">Send feedback<span class="mono">0.1.0</span></div></div>
       <div class="fb-kinds">${FB_KINDS.map(([k, n]) => `<button class="sbt ${F.kind === k ? 'on' : ''}" data-act="fbkind" data-v="${k}">${n}</button>`).join('')}</div>`;
  const ph = F.crash ? 'What were you doing when it happened? (not needed)' : F.kind === 'idea' ? 'What would you like Moody to do?' : 'What did you do, what did you expect, and what happened instead?';
  return `${head}
    <div class="fb-body">
      <textarea id="fbtext" placeholder="${ph}" spellcheck="true">${esc(F.text)}</textarea>
      <input id="fbmail" placeholder="Your email, if you would like an answer" value="${esc(F.mail)}" autocomplete="email">
      ${check('log', F.log, 'Send the log of ' + (F.crash ? 'that' : 'this') + ' run', `The last ${FB_LOG} lines: what Moody did and said. Your home folder is written ~.`)}
      ${F.crash ? check('always', F.always, 'Send crash reports from now on without asking', 'Settings → Reports can take it back.') : check('shot', F.shot, 'Send a picture of the window', 'As it was when you chose Send feedback, without this window.')}
      <div class="fb-what"><button class="fold" data-act="fbwhat">${ic(F.what ? 'fdown' : 'right', 's12')}</button><span data-act="fbwhat">What is sent</span>
        ${F.what ? `<ul>${fbSent().map(l => `<li>${esc(l)}</li>`).join('')}</ul>` : ''}</div>
    </div>
    <div class="abf fb-foot"><span>${F.error ? `<span class="err">${esc(F.error)}</span>` : 'Goes to Moody’s makers through Sentry, in the EU'}</span><span style="flex:1"></span>
      <button class="sbt" data-act="fbcancel">${F.crash ? 'Don’t send' : 'Cancel'}</button><button class="sbt on ${can ? '' : 'off'}" data-act="fbsend" ${can ? '' : 'aria-disabled="true"'} ${tip(can ? 'Send it' : 'Say something first', '⌘↩')}>Send</button></div>`;
}
function drawFeedback() {
  win.querySelectorAll('.fbw, .fbscrim').forEach(el => el.remove()); if (!S.fb) return;
  const sc = document.createElement('div'); sc.className = 'scrim fbscrim'; win.appendChild(sc); // a click beside it does nothing: words are not lost by a slip
  const d = document.createElement('div'); d.className = 'abw fbw'; d.dataset.zone = 'feedback'; d.innerHTML = feedbackHTML();
  win.appendChild(d); const t = d.querySelector('#fbtext'); if (t && !S.fb.crash) t.focus({ preventScroll: true });
}
// another state to jump to closes it
const resetExtrasFb = resetExtras;
resetExtras = () => { resetExtrasFb(); S.fb = null; };
const drawOverlaysFb = drawOverlays;
drawOverlays = () => { drawOverlaysFb(); drawFeedback(); };
const fb0 = crash => ({ kind: 'wrong', text: '', mail: '', log: true, shot: false, always: false, what: false, crash: crash || null, error: null });
function fbRedraw() { const d = win.querySelector('.fbw'); if (!d) return render(); const a = document.activeElement?.id; d.innerHTML = feedbackHTML(); if (a) d.querySelector('#' + a)?.focus({ preventScroll: true }); }
win.addEventListener('input', e => { if (!S.fb) return; if (e.target.id === 'fbtext') { S.fb.text = e.target.value; const s = win.querySelector('[data-act="fbsend"]'); const can = S.fb.crash || S.fb.text.trim(); s.classList.toggle('off', !can); s.toggleAttribute('aria-disabled', !can); } if (e.target.id === 'fbmail') S.fb.mail = e.target.value; });
function fbSend() {
  const F = S.fb; if (!F.crash && !F.text.trim()) return;
  if (F.mail.trim() && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(F.mail.trim())) { F.error = 'That is not an email address'; return fbRedraw(); }
  S.msg = F.crash ? (F.always ? 'The crash report was sent: thank you. Later ones go without asking' : 'The crash report was sent: thank you') : 'Your feedback was sent: thank you';
  S.fb = null; render(); focusWin();
}
Object.assign(ACT2, {
  fbkind: v => { S.fb.kind = v; fbRedraw(); },
  fbcheck: v => { S.fb[v] = !S.fb[v]; fbRedraw(); },
  fbwhat: () => { S.fb.what = !S.fb.what; fbRedraw(); },
  fbcancel: () => { const crash = S.fb.crash; S.fb = null; S.msg = crash ? 'The crash report was thrown away' : ''; render(); focusWin(); },
  fbsend: () => fbSend(),
});
// The window takes every key but a command's: Esc cancels, ⌘↩ sends
win.addEventListener('keydown', e => {
  if (!S.fb) return;
  if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); return ACT2.fbcancel(); }
  if (e.metaKey && e.key === 'Enter') { e.preventDefault(); e.stopImmediatePropagation(); return fbSend(); }
  if (!e.metaKey) e.stopImmediatePropagation();
}, true);
CMDS.push(
  { n: 'Send feedback…', id: 'feedback.open', k: '', alias: 'bug, idea, problem, report, suggestion, tell, contact', f: () => { S.settings = null; S.about = null; S.fb = fb0(); render(); } },
  { n: 'Show Moody’s logs', id: 'logs.show', k: '', alias: 'log, crash, diagnostics', act: 'toast', v: 'Shows moody.log in the Finder, the four runs before it beside it' },
);
Object.assign(DEMOS, {
  feedback: () => { calm(); S.fb = fb0(); S.fb.text = 'Dragging a fade on the vocal take made the item jump a bar to the left.'; S.fb.what = true; },
  crash: () => { calm(); S.fb = fb0('index out of bounds: the len is 3 but the index is 7, in moody_ui::takes::comp_at'); S.msg = 'Recovered 2 changes from before the crash'; },
});
