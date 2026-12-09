// The board: reads every feature's file (features/list.json names them), shows the list, a card, or the log.
'use strict';
{
  const view = document.getElementById('view');
  const NAME = { proposal: 'Proposal, waiting on you', part: 'Built, a part proposed', try: 'Built, waiting for your try', built: 'Built', ref: 'Reference' };
  const RANK = { proposal: 0, part: 1, try: 2, built: 3, ref: 4 };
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
      return { id, el: a, area: d.area || 'Reference', status: d.status || 'built', date: d.date || '', prs: d.prs || '',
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
    const tryit = F.filter(f => f.status === 'try').sort(byDate);
    const n = s => F.filter(f => f.status === s).length;
    let h = `<header class="boardh"><h1>What the window does, and what is next</h1>
      <p class="lede">One line per feature. A feature opens as a short card: what it is, a way to try it in the mock, what was decided and what is still open. The full text for whoever builds it is in the repo.</p>
      <div class="counts"><span><b>${mine.length}</b>waiting on you</span><span><b>${tryit.length}</b>built, to try</span><span><b>${n('built')}</b>built</span></div></header>`;
    h += group('Waiting on you', mine, 'proposals, and built features with a part still proposed');
    h += group('Built, waiting for your try', tryit);
    for (const a of AREAS) h += group(a, F.filter(f => f.area === a && (f.status === 'built' || f.status === 'ref')).sort((x, y) => RANK[x.status] - RANK[y.status]));
    return h;
  }

  function card(f) {
    const el = f.el.cloneNode(true);
    el.classList.add('card1');
    const meta = document.createElement('div');
    meta.className = 'meta';
    meta.innerHTML = `<span class="stchip"><span class="dot ${f.status}"></span>${NAME[f.status]}</span>${f.date ? `<span>${esc(f.date)}</span>` : ''}${f.prs ? `<span>PRs ${esc(f.prs)}</span>` : ''}`;
    el.querySelector('.line')?.after(meta);
    el.insertAdjacentHTML('afterbegin', `<div class="crumb"><a href="#">Board</a> · ${esc(f.area)}</div>`);
    el.insertAdjacentHTML('beforeend', `<p class="builders">For whoever builds it: sizes, the code, gestures and tests are in <a href="${DETAILS}${f.id}.md">docs/design/details/${f.id}.md</a>.</p>`);
    return el.outerHTML;
  }

  function log() {
    const L = F.flatMap(f => [...f.el.querySelectorAll('ul.decided li')].map(li => ({ f, d: li.dataset.date || '', html: li.innerHTML })));
    L.sort((a, b) => b.d.localeCompare(a.d));
    return `<header class="boardh"><h1>Decision log</h1><p class="lede">Every decision on every card, newest first. Each line links to its feature.</p></header>`
      + L.map(x => `<div class="logl"><span class="d">${esc(x.d)}</span><a href="#${x.f.id}">${esc(x.f.title)}</a><span class="x">${x.html}</span></div>`).join('');
  }

  function route() {
    const id = location.hash.slice(1);
    const f = F.find(x => x.id === id);
    document.body.classList.toggle('feature', !!f);
    view.innerHTML = f ? card(f) : id === 'log' ? log() : board();
    // a card's own states come first; the board keeps every state under the mock
    document.getElementById('mockwrap').querySelector('.mockh').textContent = f ? 'The mock' : 'The window, as a mock';
    if (f || id === 'log') scrollTo(0, 0); else if (id) scrollTo(0, 0);
  }

  // the card's buttons are loaded after the mock bound its own: play them here
  view.addEventListener('click', e => {
    const b = e.target.closest('[data-demo]');
    if (!b || typeof DEMOS === 'undefined' || !DEMOS[b.dataset.demo]) return;
    DEMOS[b.dataset.demo](); render();
    win.scrollIntoView({ behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'center' });
    focusWin();
  });
  addEventListener('hashchange', route);
  load().catch(e => { view.innerHTML = `<p class="loading">Could not load the features: ${esc(e.message)}</p>`; });
}
