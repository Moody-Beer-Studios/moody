# One-off: splits the design page into a board, one file per feature, and builder details for the repo.
import re, html, json, os, sys, subprocess, shutil
src, out, details = sys.argv[1], sys.argv[2], sys.argv[3]
s = open(os.path.join(src, 'index.html')).read()
secs = [(m.start(), m.group(1)) for m in re.finditer(r'<section[^>]*\bid="([^"]+)"', s)]
bodies = {}
for i, (p, id) in enumerate(secs):
    end = s.index('</section>', p) + len('</section>')
    bodies[id] = s[p:end]

# demo labels from the stage bars
demos = dict(re.findall(r'data-demo="([^"]+)">([^<]+)<', s[:s.index('<section class="sec"')]))
A = {'win': 'The window', 'fx': 'Sound and fx', 'tl': 'Timeline', 'ed': 'Editor', 'play': 'Playing', 'proj': 'Project and files', 'hands': 'Hands and keys', 'ref': 'Reference'}
# id: area, status, title, demos, date
M = {
 'model': ('win', 'built', 'Layouts and the three sets of headers', 'default ledit lmix lscreens', '2026-11-27'),
 'top': ('win', 'built', 'Top bar', 'default', ''),
 'headers': ('win', 'built', 'Track headers', 'compact', '2026-11-27'),
 'hiding': ('win', 'built', 'Left zone: inspector and track list', 'tracks inspector', ''),
 'mixer': ('win', 'built', 'Mixer and Path', 'path', ''),
 'strips': ('win', 'proposal', 'Headers in place of the mixer', '', '2026-12-02'),
 'status': ('win', 'built', 'Status line', '', ''),
 'lower': ('win', 'built', 'Panels, docks and windows', '', ''),
 'rest': ('win', 'built', 'Settings, drops and notices', 'settings drop', ''),
 'about': ('win', 'built', 'About window', 'about', ''),
 'defaults': ('win', 'proposal', 'What a new install shows', 'default', ''),
 'plugins': ('fx', 'built', 'Plug-in and built-in windows', 'plugin builtin', ''),
 'builtins': ('fx', 'built', 'Gate, delay, saturator, tuner', 'newfx', ''),
 'reverbs': ('fx', 'built', 'Special reverbs', 'reverbs1 reverbs2', '2026-11-28'),
 'delays': ('fx', 'built', 'Special delays', 'delays1 delays2', '2026-11-29'),
 'guitar': ('fx', 'try', 'Guitar fx and a pedal board', 'board boardnam boardbass boardmix gfx1 gfx2', '2026-12-09'),
 'items': ('tl', 'built', 'Items and their zones', 'items', ''),
 'takes': ('tl', 'built', 'Take lanes and comps', 'takes', ''),
 'automation': ('tl', 'built', 'Automation rows', 'automation', ''),
 'groups': ('tl', 'built', 'Folders, groups and presets', '', ''),
 'ruler': ('tl', 'built', 'Ruler and global lanes', '', ''),
 'navigation': ('tl', 'built', 'Zoom, scroll, follow', '', ''),
 'recording': ('tl', 'built', 'Recording', '', ''),
 'arrangements': ('tl', 'built', 'Arrangements', 'arrangement', ''),
 'editor': ('ed', 'built', 'Editor: piano roll and drum grid', 'editor drums quint', ''),
 'audio': ('ed', 'built', 'Audio in the Editor', 'audw audp', ''),
 'free': ('play', 'built', 'Playing free, the grid follows', '', '2026-12-03'),
 'follow': ('play', 'built', 'Drums that follow a track', 'follow1 follow2', '2026-12-06'),
 'trackpad': ('play', 'try', 'Trackpad drums', 'trackpad1 trackpad2 trackpad3', '2026-12-07'),
 'trackpad-notes': ('play', 'try', 'Trackpad notes', 'notes1 notes2 notes3', '2026-12-09'),
 'comments': ('proj', 'part', 'Comments and the assistant', 'comments commentsread', ''),
 'panels': ('proj', 'built', 'Render, click and Media files', 'render clickp media', ''),
 'info': ('proj', 'part', 'Properties and missing files', 'info', ''),
 'history': ('proj', 'built', 'Undo history', 'history historyalone', '2026-12-01'),
 'templates': ('proj', 'try', 'Project templates', 'tplnew tplimport tplsave', '2026-12-08'),
 'reaper': ('proj', 'built', 'Coming from REAPER', '', '2026-11-30'),
 'feedback': ('proj', 'built', 'Feedback and crash reports', 'feedback crash', '2026-12-01'),
 'palette': ('hands', 'built', 'Palette', 'palette', ''),
 'menus': ('hands', 'built', 'Menu bar and right-click menus', '', ''),
 'tools': ('hands', 'built', 'One pointer: no tools to pick', '', '2026-12-04'),
 'interactions': ('hands', 'built', 'Every pointer gesture, by place', '', ''),
 'icons': ('hands', 'part', 'Icons', '', ''),
 'mouse': ('hands', 'part', 'How things answer the mouse', '', ''),
 'pointers': ('hands', 'built', 'Pointer shapes', '', ''),
 'open': ('ref', 'proposal', 'Open questions', '', '2026-11-28'),
 'borrowed': ('ref', 'ref', 'What came from where', '', ''),
}
order = [id for _, id in secs if id in M]
assert set(M) == set(order) | set(), set(M) ^ set(order)

def text(x): return re.sub(r'\s+', ' ', html.unescape(re.sub(r'<[^>]+>', '', x))).strip()
def esc(x): return html.escape(x, quote=True)

os.makedirs(os.path.join(out, 'features'), exist_ok=True)
os.makedirs(details, exist_ok=True)
for id in order:
    area, st, title, dm, date = M[id]
    b = bodies[id]
    hd = re.search(r'<header>(.*?)</header>', b, re.S).group(1)
    line = text(re.search(r'<h2>(.*?)</h2>', hd, re.S).group(1))
    lede = re.search(r'<p>(.*?)</p>', hd, re.S)
    lede = lede.group(1).strip() if lede else ''
    stat = ' · '.join(text(t) for t in re.findall(r'<span class="tag[^"]*">(.*?)</span>', hd, re.S))
    # builder details: the whole old section, as markdown
    md = subprocess.run(['pandoc', '-f', 'html', '-t', 'gfm-raw_html', '--wrap=none'], input=b, capture_output=True, text=True, check=True).stdout
    md = re.sub(r'\n{3,}', '\n\n', md); md = re.sub(r'\]\(#([a-z-]+)\)', lambda m: f'](' + (m.group(1) if m.group(1) in M else '') + '.md)' if m.group(1) in M else m.group(0), md)
    with open(os.path.join(details, id + '.md'), 'w') as f:
        f.write(f'# {title}\n\nBuilder details for the design page\'s `#{id}` ({line}). The page itself has the short card; this is\n'
                f'the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".\n\n{md.strip()}\n')
    hand = os.path.join(sys.argv[4], id + '.html') if len(sys.argv) > 4 else ''
    if hand and os.path.exists(hand):
        shutil.copy(hand, os.path.join(out, 'features', id + '.html'))
        continue
    tries = ''.join(f'<button class="chipbtn" data-demo="{d}">{esc(demos[d])}</button>' for d in dm.split())
    with open(os.path.join(out, 'features', id + '.html'), 'w') as f:
        f.write(f'''<article data-area="{A[area]}" data-status="{st}" data-date="{date}" data-prs="">
<h1>{esc(title)}</h1>
<p class="line">{esc(line)}</p>
{f'<div class="tries">{tries}</div>' if tries else ''}
<div class="what"><p>{lede}</p></div>
<p class="was">Was: {esc(stat) or '–'}</p>
<p class="stub">This card is not written yet: what stands above is the old section's opening.</p>
</article>
''')
json.dump(order, open(os.path.join(out, 'features', 'list.json'), 'w'), indent=0)
print(len(order), 'features')
