#!/usr/bin/env python3
"""Builds docs/prototypes/registry-survey-drawn-mockup.html from the captured ribbon snaps (as ribbon-registry-snaps/build.py does)."""
import re, sys
D = sys.argv[1]  # docs/prototypes
SN = f'{D}/ribbon-registry-snaps'

def load(n): return open(f'{SN}/{n}.html').read()
def parts(n):
    h = load(n)
    nav = re.search(r'<nav class="tabs.*?</nav>', h, re.S).group(0)
    secs = re.findall(r'<section class="svelte-r6mtbs">.*?</section>', h, re.S)
    d = {}
    for s in reversed(secs):
        name = re.search(r'<div class="gname[^"]*">([^<]*)</div>', s).group(1)
        if name in d: break
        d[name] = s
    return nav, d
def rename(sec, new): return re.sub(r'(<div class="gname[^"]*">)[^<]*(</div>)', lambda m: m.group(1) + new + m.group(2), sec)
def tab(nav, title): return re.sub(r'(data-tour="tab-context"[^>]*>)[^<]*(<)', lambda m: m.group(1) + title + m.group(2), nav)
def header(nav, secs): return f'<header class="svelte-r6mtbs">{nav}<div class="bar svelte-r6mtbs">{"".join(secs)}</div></header>'
def strip_benchmark(sec): return re.sub(r'<button[^>]*>(?:(?!</button>).)*Benchmark</span></button>', '', sec, flags=re.S)
NOTE_INPUT = '<input type="text" value="{v}" placeholder="{p}" class="svelte-mej1z5" style="width:{w}px">'
def fill_note(sec, v='', p='Note', w=200):
    return sec.replace('<span class="cell svelte-1wy4fr"><!----></span>', '<span class="cell svelte-1wy4fr">' + NOTE_INPUT.format(v=v, p=p, w=w) + '</span>', 1)

# ---- registry cells drawn the way RegistryGroup draws them (same classes as the captured groups) ----
NW = lambda n: ' nw' if n else ''
def sec(name, inner): return f'<section class="svelte-r6mtbs"><div class="btns svelte-r6mtbs">{inner}</div> <div class="gname svelte-r6mtbs">{name}</div></section>'
def grid(cols, *cells): return f'<div class="grid svelte-1wy4fr" style="--cols: {cols};">{"".join(cells)}</div>'
def c_select(label, value, options=(), new=False, various=False, w=None):
    opts = ('<option selected>VARIOUS</option>' if various else '') + ''.join(f'<option{"" if various or o != value else " selected"}>{o}</option>' for o in ([value] if value not in options else []) + list(options))
    st = f' style="width:{w}px"' if w else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <select class="svelte-1wy4fr"{st}>{opts}</select></label></span>'
def c_text(label, value, new=False, various=False, w=150):
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="text" class="svelte-mej1z5" value="{"" if various else value}" placeholder="{"VARIOUS" if various else label}" style="width:{w}px"></label></span>'
def c_check(label, on=False, new=False):
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="chk svelte-1wy4fr"><input type="checkbox" class="svelte-1wy4fr"{" checked" if on else ""}><span>{label}</span></label></span>'
def c_info(label, value):
    return f'<span class="cell svelte-1wy4fr nw info-c"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <span class="ro">{value}</span></label></span>'
def c_length(label, value, unit='ft', w=46):
    return f'<span class="cell svelte-1wy4fr"><span class="field svelte-14rlkxc"><label class="svelte-14rlkxc">{label}</label> <input class="svelte-14rlkxc" value="{value}" style="width:{w}px"> <span class="unit svelte-14rlkxc">{unit}</span></span></span>'
def c_angle(label, value):
    return f'<span class="cell svelte-1wy4fr"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="text" class="svelte-mej1z5" value="{value}" style="width:44px;text-align:right">°</label></span>'
def c_press2(label, a, b, state, new=True):
    # state: 'a', 'b' or 'mixed' (VARIOUS)
    pa = ' aria-pressed="true"' if state == 'a' else ''
    pb = ' aria-pressed="true"' if state == 'b' else ''
    mx = ' mixed' if state == 'mixed' else ''
    hint = '<span class="vari">VARIOUS</span>' if state == 'mixed' else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><span class="lb2">{label}</span> <button class="small{mx}"{pa}>{a}</button><button class="small{mx}"{pb}>{b}</button>{hint}</span>'

ICON = {
    'refit': '<path d="M3 17c3-9 6-9 9-3s6 6 9-3"/>',
    'swap': '<path d="m21 16-4 4-4-4M17 20V4M3 8l4-4 4 4M7 4v16"/>',
    'level': '<path d="m12 2 10 5-10 5L2 7z"/><path d="m2 12 10 5 10-5"/><path d="m2 17 10 5 10-5"/>',
    'pattern': '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M3 9h18M3 15h18M9 3v18M15 3v18"/>',
    'reset': '<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/>',
    'check': '<path d="M20 6 9 17l-5-5"/>',
}
def tool(icon, label, new=False, title=''):
    t = f' title="{title}"' if title else ''
    return f'<button class="tool svelte-r6mtbs{NW(new)}"{t}><span class="ico svelte-r6mtbs"><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{ICON[icon]}</svg></span> <span class="svelte-r6mtbs">{label}</span></button>'
def what(a, b): return f'<div class="what svelte-1wy4fr"><span class="svelte-1wy4fr">{a}</span> <span class="muted svelte-1wy4fr">{b}</span></div>'
def ribbon(h, caption, notes=''):
    return f'<figure><figcaption>{caption}</figcaption><div class="frame">{h}</div>{notes}</figure>'

TRIPS = ['Nov 29 · Lower Pitfall', 'Dec 6 · Upper series', 'Oct 18 · Survey 13']
STATUS = ['—', 'open', 'assigned', 'pushed', 'closed', 'not a lead']
CLASSES = ['None', 'Feature', 'Ridge', 'Generic', 'Backsight']
SYMBOLS = ['Stalagmite', 'Stalactite', 'Column', 'Breakdown', 'Pool', 'Bats', 'Survey benchmark']

nav_s, ts = parts('today-station'); _, rs = parts('reg-station')
nav_l, tl = parts('today-leg'); _, rl = parts('reg-leg')
nav_ln, tln = parts('today-line'); _, rln = parts('reg-line')
nav_n2, n2 = parts('now-stations2')

lead_one = sec('Lead', grid(2,
    c_select('Status', 'assigned', STATUS, new=True, w=90),
    c_text('Who has it', 'Ana R.', new=True, w=80),
    c_text('Team note', 'Bring the small drill', new=True, w=150)))
name_one = sec('Name', grid(1, c_text('Name', 'B23.1', new=True, w=56)))
station_actions = rename(strip_benchmark(ts['Mark']), 'Actions')

# 1. one station
st_what = ts['Station']
f1 = ribbon(header(tab(nav_s, 'Station'), [st_what, name_one, fill_note(rs['Note'], 'Lead continues low on the left', w=150), rs['Dimensions'], rs['Mark'], lead_one, station_actions]),
    'One station: B23.1',
    '<ul><li><b>Name</b> (new): only when exactly one station is picked. Renaming goes through the Notebook\'s rename (<code>cave_notebook::rename_station</code>): a name another station has is refused and the field goes back; undo is in this ribbon\'s survey history.</li>'
    '<li><b>Lead</b> group (new): Status, Who has it and Team note, the same three things the Stations panel\'s columns edit. Team note is its own setting, apart from the Note.</li>'
    '<li>B23.1 is not a fixed point, so it has no Info group (see the entrance below).</li></ul>')

# 1b. a fixed station: the Info group
st_fixed_what = st_what.replace('>B23.1<', '>B1<').replace('-75 ft elevation', '+0 ft elevation').replace('1 leg · Open end', '1 leg · Control')
info_fixed = sec('Info', grid(2, c_info('Fixed E', '1 204.6 ft'), c_info('Fixed N', '3 377.0 ft'), c_info('Fixed elev.', '+1 512.0 ft')))
f1b = ribbon(header(tab(nav_s, 'Station'), [st_fixed_what, sec('Name', grid(1, c_text('Name', 'B1', new=True, w=56))), fill_note(rs['Note'], 'Entrance, under the oak', w=150),
    rs['Dimensions'], rs['Mark'], sec('Lead', grid(2, c_select('Status', '—', STATUS, new=True, w=90), c_text('Who has it', '', new=True, w=80), c_text('Team note', '', new=True, w=150))),
    info_fixed, station_actions]),
    'A fixed station: the entrance B1',
    '<ul><li><b>Info</b> group (new, read-only): the fixed east, north and elevation, in the View tab\'s unit. Typing coordinates is not allowed (CLAUDE.md: no coordinate entry), so these are plain text, never fields.</li></ul>')

# 2. three stations, status differs
sel3 = n2['Selection'].replace('2 stations', '3 stations')
lead3 = sec('Lead', grid(2,
    c_select('Status', '', STATUS, new=True, various=True, w=90),
    c_text('Who has it', '', new=True, various=True, w=80),
    c_text('Team note', '', new=True, w=150)))
undo_done = rename(tl['Mark'], 'Actions')
f2 = ribbon(header(tab(nav_n2, 'Selection (3)'), [sel3, fill_note(n2['Note'], '', 'VARIOUS', 150), n2['Dimensions'], n2['Mark'], lead3, undo_done]),
    'Three stations: B22, B23, B23.1 (their status differs)',
    '<ul><li>No Name: renaming is for one station at a time.</li><li>Status and Who read <b>VARIOUS</b>; picking a status sets it on all three, one undo step. Team note is empty on all three, so it shows empty, not VARIOUS.</li><li>No Section action: it is for one station.</li></ul>')

# 3. one leg
leg_flags = sec('Flags', grid(3,
    c_check('Not on map'), c_check('Void shot'), c_check('Hold fixed'),
    c_check('Left out of length', new=True), c_check('No bearing recorded', new=True), c_select('Class', 'None', CLASSES, new=True, w=84)))
leg_mark = sec('Mark', grid(1, c_select('Instrument class', 'None', CLASSES, new=True, w=84)))
leg_trip = sec('Trip', grid(1, c_select('Trip', TRIPS[0], TRIPS, new=True, w=120)))
leg_info = sec('Info', grid(1, c_info('Kind', 'Leg'), c_info('Decl.', '+4.0° (trip)')))
f3 = ribbon(header(tab(nav_l, 'Survey leg'), [tl['Survey leg'], fill_note(rl['Note'], 'Stream sinks left', w=120), rl['Measured'], leg_flags, leg_trip, leg_info, undo_done]),
    'One survey leg: B23 → B23.1',
    '<ul><li><b>Trip</b> (new): moves the shot to another trip of the cave. The cave does not move: the shot keeps its length in metres and its true bearing (see the decisions).</li>'
    '<li><b>Left out of length</b> and <b>No bearing recorded</b> (new) join the Flags. No bearing never deletes a reading and never invents one.</li>'
    '<li><b>Class</b> (new, in Flags): the instrument class the instrument gave the shot (feature, ridge, generic, backsight). For a splay it decides which splay layer draws it.</li>'
    '<li><b>Info</b> (new, read-only): leg or splay, the declination its bearing used (its own, or the trip\'s), and for a splay taken in a sweep, which sweep.</li></ul>')

# 4. one symbol
sym_what = sec('Stalagmite', what('Stalagmite', 'symbol · Map'))
sym_group = sec('Symbol', grid(2, c_select('Symbol', 'Stalagmite', SYMBOLS, new=True, w=120), c_length('Size', '1.6'), c_angle('Rotation', '0')))
draw_trip = lambda v=TRIPS[0]: sec('Trip', grid(1, c_select('Trip', v, TRIPS, new=True, w=120)))
sym_actions = sec('Actions', f'<div class="btns svelte-ff9fzr">{tool("swap", "Station swap")} <button class="small">Reset style</button> {tool("check", "Done")}</div>')
f4 = ribbon(header(tab(nav_ln, 'Edit Stalagmite'), [sym_what, fill_note(rln['Note'], 'Broken tip', 'Label', 120), sym_group, draw_trip(), sym_actions, tln['Command']]),
    'One symbol: a stalagmite on the Map',
    '<ul><li><b>Symbol</b> (new): which symbol it is. It keeps its place, size, rotation and label. Several symbols picked: one choice changes them all.</li><li><b>Trip</b> (new): the trip whose ground it sits on (the trip it goes with if that trip is removed).</li></ul>')

# 5. one wall line
# the Stretches cell sits after Linetype scale (registry order), so Closed curve has a column of its own
_closed = re.search(r'<span class="cell svelte-1wy4fr"><label class="chk svelte-1wy4fr"><input type="checkbox" class="svelte-1wy4fr">Closed curve</label><!----></span>', rln['Line']).group(0)
line_sec = rln['Line'].replace('style="--cols: 2;"', 'style="--cols: 3;"', 1).replace(_closed, c_press2('All stretches', 'Straight', 'Curved', 'mixed') + _closed, 1)
assert 'Straight' in line_sec
for lab in ('Type', 'Linetype'):
    line_sec = line_sec.replace(f'<select class="svelte-1wy4fr" aria-label="{lab}">', f'<select class="svelte-1wy4fr" aria-label="{lab}" style="width:104px">')
line_actions = sec('Actions', '<div class="btns svelte-ff9fzr">'
    + tool('refit', 'Curve detail') + tool('swap', 'Station swap')
    + tool('level', 'Other level', new=True, title='This line starts where two passages overlap: hang it on the leg B12 → B13 instead')
    + tool('pattern', 'Edit pattern…') + ' <button class="small">Reset style</button> ' + tool('check', 'Done') + '</div>')
wall_what = sec('Wall', what('Wall', 'line · Map · 9 points'))
f5 = ribbon(header(tab(nav_ln, 'Edit Wall'), [wall_what, fill_note(rln['Note'], '', 'Note', 120), line_sec, draw_trip(), line_actions, tln['Command']]),
    'One wall line on the Map (two of its eight stretches are straight)',
    '<ul><li><b>All stretches</b> (new): <b>Straight</b> or <b>Curved</b> sets every stretch at once; one at a time stays on the grip bar\'s Make straight / Make curved. This wall has some of each, so neither button is pressed and it reads VARIOUS (dashed).</li>'
    '<li><b>Other level</b> (new place): the button that appears today only just after drawing a line over two overlapping passages. Now it is in Actions whenever one such Map line is picked. It is an action, not a setting.</li>'
    '<li>No colour: lines and areas are drawn in their type\'s ink (see the decisions).</li></ul>')

# ---- phones ----
def prow(lb, inner, new=False): return f'<div class="row"><span class="lb"><span class="marklbl{" nw lbdot" if new else ""}">{lb}</span></span>{inner}</div>'
def psel(v, o=()): return '<select>' + (f'<option selected>{v}</option>' if v not in o else '') + ''.join(f'<option{" selected" if x == v else ""}>{x}</option>' for x in o) + '</select>'
def pchk(lb, on=False, new=False): return f'<label class="row pchk"><input type="checkbox"{" checked" if on else ""}><span class="marklbl{" nw lbdot" if new else ""}">{lb}</span></label>'
def pnum(lb, v, unit): return prow(lb, f'<input class="n" value="{v}"><span class="unit">{unit}</span>')
sketch = '''<svg viewBox="0 125 360 215" preserveAspectRatio="xMidYMid slice"><rect width="360" height="400" fill="var(--bg)"/>
  <path d="M-10 250 C60 210,110 205,150 210 C210 170,250 160,290 150 C320 140,350 132,380 130" fill="none" stroke="#a9b8c6" stroke-width="1.4"/><path d="M-10 320 C60 300,110 290,150 288 C210 260,250 248,290 240 C320 232,350 226,380 222" fill="none" stroke="#a9b8c6" stroke-width="1.4"/>
  <polyline points="20,280 100,255 180,240 250,200 330,180" fill="none" stroke="#ecf5fe" stroke-width="1.6"/>
  {extra}
  ''' + ''.join(f'<circle cx="{x}" cy="{y}" r="3.5" fill="#188cff"/><text x="{x - 10}" y="{y + 18}" font-size="11" fill="#788ca1">{l}</text>' for x, y, l in [(20, 280, 'B21'), (100, 255, 'B22'), (180, 240, 'B23'), (250, 200, 'B23.1'), (330, 180, 'B24')]) + '</svg>'
appbar = '<div class="appbar"><span class="pill">Survey</span><span class="pill on">Sketch</span><span class="pill">Map</span><span class="pill">Cave</span></div>'
phone_station = f'''<div class="phn tall"><div class="status">9:41</div>{appbar}<div class="canvas">{sketch.replace('{extra}', '<circle cx="250" cy="200" r="11" class="sel-ring"/>')}
<div class="strip"><header><strong>Station</strong><span class="what">B23.1 · −75 ft · 1 leg · Open end</span><button class="done">Done</button></header><div class="body">
<div class="gh">Name</div>{prow('Name', '<input value="B23.1">', True)}
<div class="gh">Note</div><textarea placeholder="Note">Lead continues low on the left</textarea>
<div class="gh">Dimensions</div>{pnum('Left', '2', 'ft')}{pnum('Right', '2', 'ft')}{pnum('Up', '3', 'ft')}{pnum('Down', '1', 'ft')}
<div class="gh">Mark</div>{pchk('Benchmark')}
<div class="gh">Lead</div>{prow('Status', psel('assigned', STATUS), True)}{prow('Who', '<input value="Ana R.">', True)}{prow('Team', '<input value="Bring the small drill">', True)}
<div class="btnrow" style="margin-top:4px"><button class="pbtn">Section</button><button class="pbtn">Undo</button></div>
</div></div></div></div>'''
phone_leg = f'''<div class="phn tall"><div class="status">9:41</div>{appbar}<div class="canvas">{sketch.replace('{extra}', '<polyline points="180,240 250,200" fill="none" stroke="#188cff" stroke-width="5" stroke-opacity=".55"/>')}
<div class="strip"><header><strong>Survey leg</strong><span class="what">B23 → B23.1 · Nov 29 · Lower Pitfall</span><button class="done">Done</button></header><div class="body">
<div class="gh">Note</div><textarea placeholder="Note">Stream sinks under the left wall</textarea>
<div class="gh">Measured</div>{pnum('Tape', '18.4', 'ft')}{pnum('Azimuth', '312.5', '°')}{pnum('Incl.', '−6.0', '°')}{pnum('Back az.', '', '°')}{pnum('Back inc.', '', '°')}
<div class="gh">Flags</div>{pchk('Not on map')}{pchk('Void shot')}{pchk('Hold fixed')}{pchk('Left out of length', new=True)}{pchk('No bearing recorded', new=True)}{prow('Class', psel('None', CLASSES), True)}
<div class="gh">Trip</div>{prow('Trip', psel(TRIPS[0], TRIPS), True)}
<div class="gh">Info</div>{prow('Kind', '<span class="ro">Leg</span>', True)}{prow('Decl.', '<span class="ro">+4.0° (the trip\'s)</span>', True)}
<div class="btnrow" style="margin-top:4px"><button class="pbtn">Undo</button></div>
</div></div></div></div>'''

media = open(f'{D}/media-registry-mockup.html').read().split('\n')
start = next(i for i, l in enumerate(media) if 'phones ----' in l)
end = next(i for i, l in enumerate(media) if '.phn .sel-ring' in l)
phone_css = '\n'.join(media[start:end + 1])

page = open(sys.argv[2]).read()
page = page.replace('/*PHONECSS*/', phone_css)
page = page.replace('<!--DESK-->', f1 + f1b + f2 + f3 + f4 + f5)
page = page.replace('<!--PHONES-->', f'<div class="phones"><div class="pcol"><p class="why">One station picked on the phone\'s sketch: the whole strip (it scrolls in the app; drawn tall here to show every row).</p>{phone_station}</div><div class="pcol"><p class="why">One leg picked: the whole strip, drawn tall the same way.</p>{phone_leg}</div></div>')
open(f'{D}/registry-survey-drawn-mockup.html', 'w').write(page)
print('ok', len(page))
