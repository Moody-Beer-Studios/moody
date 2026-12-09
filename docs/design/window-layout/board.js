// The board: reads every feature's file (features/list.json names them), shows the list, a card, or the log.
'use strict';
{
  const view = document.getElementById('view');
  const NAME = { proposal: 'Proposal, waiting on you', part: 'Decided, with a part proposed', decided: 'Decided', ref: 'Reference' };
  const RANK = { proposal: 0, part: 1, decided: 2, ref: 3 };
  const AREAS = ['The window', 'Sound and fx', 'Timeline', 'Editor', 'Playing', 'Project and files', 'Hands and keys', 'Reference'];
  const DETAILS = 'https://github.com/berendkleinhaneveld/moody/blob/master/docs/design/details/';
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
  let F = [];

  async function load() {
    const ids = await (await fetch('features/list.json')).json();
    const docs = await Promise.all(ids.map(id => fetch(`features/${id}.html`).then(r => r.text()).catch(() => '')));
    F = ids.map((id, i) => {
      const a = new DOMParser().parseFromString(docs[i], 'text/html').querySelector('article');
      if (!a) return null;
      const d = a.dataset;
      return { id, el: a, area: d.area || 'Reference', status: d.status || 'decided', date: d.date || '',
        title: a.querySelector('h1')?.textContent || id, line: a.querySelector('.line')?.textContent || '',
        waiting: !!a.querySelector('.waiting'), stub: !!a.querySelector('.stub') };
    }).filter(Boolean);
    route();
  }

  const row = f => `<a class="row" href="#${f.id}"><span class="dot ${f.status}" title="${NAME[f.status]}"></span><span class="t">${esc(f.title)}</span><span class="l">${esc(f.line)}</span><span class="d">${esc(f.date)}</span></a>`;
  const group = (h, xs, note = '') => xs.length ? `<div class="group"><h2>${h}<small>${note}</small></h2><div class="rows">${xs.map(row).join('')}</div></div>` : '';
  const byDate = (a, b) => (b.date || '').localeCompare(a.date || '');

  function board() {
    const mine = F.filter(f => f.status === 'proposal' || f.status === 'part').sort((a, b) => RANK[a.status] - RANK[b.status] || byDate(a, b));
    let h = `<header class="boardh"><h1>How the window looks and works</h1>
      <p class="lede">One line per feature. Each opens as a card: the design first, in the mock, then what it is, what was decided and what is still open. What is built of it, and the details for whoever builds it, are in the repo (<code>docs/design/STATUS.md</code>).</p>
      <div class="counts"><span><b>${mine.length}</b>waiting on you</span><span><b>${F.length - mine.length}</b>decided</span><a href="#log">Decision log</a></div></header>`;
    h += group('Waiting on you', mine, 'proposals, and decided features with a part still proposed');
    for (const a of AREAS) h += group(a, F.filter(f => f.area === a && !mine.includes(f)).sort((x, y) => RANK[x.status] - RANK[y.status]));
    return h;
  }

  function card(f) {
    const el = f.el.cloneNode(true);
    el.classList.add('card1');
    const meta = document.createElement('div');
    meta.className = 'meta';
    meta.innerHTML = `<span class="stchip"><span class="dot ${f.status}"></span>${NAME[f.status]}</span>${f.date ? `<span>last decided ${esc(f.date)}</span>` : ''}`;
    el.querySelector('.line')?.after(meta);
    // a card's own picture, if it has one, stands in for the mock
    const fig = el.querySelector('.figure');
    const slot = document.createElement('div');
    slot.className = 'slot';
    meta.after(slot);
    if (fig) slot.append(fig);
    el.insertAdjacentHTML('afterbegin', `<div class="crumb"><a href="#">Board</a> · ${esc(f.area)}</div>`);
    el.insertAdjacentHTML('beforeend', `<p class="builders">What is built of it: <a href="https://github.com/berendkleinhaneveld/moody/blob/master/docs/design/STATUS.md">docs/design/STATUS.md</a>. Sizes, the code, gestures and tests: <a href="${DETAILS}${f.id}.md">docs/design/details/${f.id}.md</a>.</p>`);
    return el.outerHTML;
  }

  // the design comes first on a card: the mock, in the card's first state, right under the title
  function design(f, mw) {
    const slot = view.querySelector('.slot');
    // a figure the mock draws (the icon sheet, the five states, the menu plan) is moved in, listeners and all
    for (const fig of view.querySelectorAll('[data-move]')) { const x = document.getElementById(fig.dataset.move); if (x) fig.append(x); }
    const tries = view.querySelector('.tries');
    slot.append(mw);
    if (tries) mw.querySelector('.mockh').after(tries);
    const first = tries?.querySelector('[data-demo]')?.dataset.demo || 'default';
    if (typeof DEMOS !== 'undefined' && DEMOS[first]) { DEMOS[first](); render(); }
    tries?.querySelector(`[data-demo="${first}"]`)?.classList.add('on');
  }

  function log() {
    const L = F.flatMap(f => [...f.el.querySelectorAll('ul.decided li')].map(li => ({ f, d: li.dataset.date || '', html: li.innerHTML })));
    L.sort((a, b) => b.d.localeCompare(a.d));
    for (const x of L) x.d = x.d || 'earlier';
    return `<header class="boardh"><h1>Decision log</h1><p class="lede">Every decision on every card, newest first. Each line links to its feature.</p></header>`
      + L.map(x => `<div class="logl"><span class="d">${esc(x.d)}</span><a href="#${x.f.id}">${esc(x.f.title)}</a><span class="x">${x.html}</span></div>`).join('');
  }

  function route() {
    const id = location.hash.slice(1);
    const f = F.find(x => x.id === id);
    document.body.classList.toggle('feature', !!f);
    // the mock goes back under the board before the view is replaced
    const mw = document.getElementById('mockwrap');
    for (const x of document.querySelectorAll('#holders > *, [data-move] > *')) document.getElementById('holders').append(x);
    mw.querySelectorAll('.tries').forEach(x => x.remove());
    document.getElementById('mockhome').after(mw);
    view.innerHTML = f ? card(f) : id === 'log' ? log() : board();
    if (f) design(f, mw);
    // a card's own states come first; the board keeps every state under the mock
    mw.querySelector('.mockh').textContent = f ? 'The design' : 'The window, as a mock';
    scrollTo(0, 0);
  }

  // the card's buttons are loaded after the mock bound its own: play them here
  view.addEventListener('click', e => {
    const b = e.target.closest('[data-demo]');
    if (!b || typeof DEMOS === 'undefined' || !DEMOS[b.dataset.demo]) return;
    DEMOS[b.dataset.demo](); render();
    b.parentElement.querySelectorAll('.on').forEach(x => x.classList.remove('on')); b.classList.add('on');
    win.scrollIntoView({ behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'center' });
    focusWin();
  });
  addEventListener('hashchange', route);
  load().catch(e => { view.innerHTML = `<p class="loading">Could not load the features: ${esc(e.message)}</p>`; });
}
