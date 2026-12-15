#!/usr/bin/env python3
"""Builds docs/prototypes/registry-trips-scans-mockup.html (piece 3 of the registry work: trips, trip members, scan pages).

    python3 docs/prototypes/tools/build_trips_scans.py docs/prototypes docs/prototypes/tools/tmpl_trips_scans.html

Same approach as build_survey_drawn.py: the tab bar, the What group and the Undo/Done group are cut from the captured
ribbon (ribbon-registry-snaps/*.html, styled by ribbon-registry-snaps/app.css); new groups are drawn with the classes
RegistryGroup.svelte uses. The phone strip's CSS is taken from media-registry-mockup.html.
"""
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
def ribbon(h, caption, notes=''): return f'<figure><figcaption>{caption}</figcaption><div class="frame">{h}</div>{notes}</figure>'


# ---- registry cells drawn the way RegistryGroup draws them (same classes as the captured groups) ----
NW = lambda n: ' nw' if n else ''
def sec(name, inner): return f'<section class="svelte-r6mtbs"><div class="btns svelte-r6mtbs">{inner}</div> <div class="gname svelte-r6mtbs">{name}</div></section>'
def grid(cols, *cells): return f'<div class="grid svelte-1wy4fr" style="--cols: {cols};">{"".join(cells)}</div>'


def c_select(label, value, options=(), new=False, various=False, w=None):
    opts = ('<option selected>VARIOUS</option>' if various else '') + ''.join(f'<option{"" if various or o != value else " selected"}>{o}</option>' for o in ([value] if value not in options else []) + list(options))
    st = f' style="width:{w}px"' if w else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <select class="svelte-1wy4fr"{st}>{opts}</select></label></span>'


def c_text(label, value, new=False, various=False, w=150, extra=''):
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="text" class="svelte-mej1z5" value="{"" if various else value}" placeholder="{"VARIOUS" if various else label}" style="width:{w}px">{extra}</label></span>'


def c_date(label, value, new=False, various=False):
    v = '' if various else value
    ph = ' placeholder="VARIOUS"' if various else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="{"text" if various else "date"}" class="svelte-mej1z5 dt" value="{v}"{ph}></label></span>'


def c_angle(label, value, new=False, various=False, warn=''):
    w = f'<span class="warnico" title="{warn}">⚠</span>' if warn else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="text" class="svelte-mej1z5" value="{"" if various else value}" placeholder="{"VARIOUS" if various else ""}" style="width:{64 if various else 44}px;text-align:right">°{w}</label></span>'


def c_check(label, on=False, new=False, mixed=False, quiet=False):
    m = ' style="outline:1px dashed var(--accent);outline-offset:1px"' if mixed else ''
    hint = '<span class="vari">VARIOUS</span>' if mixed and not quiet else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="chk svelte-1wy4fr"><input type="checkbox" class="svelte-1wy4fr"{" checked" if on else ""}{m}><span>{label}</span>{hint}</label></span>'


def c_info(label, value):
    return f'<span class="cell svelte-1wy4fr nw info-c"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <span class="ro">{value}</span></label></span>'


def c_range(label, value, shown, new=False, various=False):
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="range" class="svelte-1wy4fr" min="0" max="1" step="0.05" value="{value}" style="width:56px{';opacity:.5' if various else ''}"> <span class="muted svelte-1wy4fr">{"VARIOUS" if various else shown}</span></label></span>'


def c_seg(label, choices, on, new=False, various=False):
    b = ''.join(f'<button class="small{" mixed" if various else ""}"' + (' aria-pressed="true"' if c == on and not various else '') + f'>{c}</button>' for c in choices)
    hint = '<span class="vari">VARIOUS</span>' if various else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><span class="lb2">{label}</span> <span class="segc">{b}</span>{hint}</span>'


def c_team(chips, add='Add', new=True):
    """chips: (name, role, state) with state '' (on every picked trip), 'pick' (picked member) or 'k of n' (on some)."""
    out = []
    for name, role, st in chips:
        r = f'<span class="role"> · {role}</span>' if role else ''
        if st and st != 'pick':
            out.append(f'<span class="tchip part" title="On {st} of the picked trips">{name}{r}<span class="of">{st}</span><button class="plus" title="Add {name} to all the picked trips">+</button><button class="x" title="Take {name} off every picked trip">×</button></span>')
        else:
            out.append(f'<span class="tchip{" pick" if st == "pick" else ""}">{name}{r}<button class="x">×</button></span>')
    out.append(f'<button class="tadd2" title="Type a name: this cave\'s cavers are offered first">+ {add}</button>')
    return f'<span class="cell svelte-1wy4fr{NW(new)}" style="display:block"><div class="tchips">{"".join(out)}</div></span>'


def c_ticks(label, items, new=True):
    """items: (label, state) with state True, False or 'k of n' (linked for some of the picked pages)."""
    cells = []
    for lb, st in items:
        if st is True or st is False:
            cells.append(f'<label><input type="checkbox"{" checked" if st else ""}>{lb}</label>')
        else:
            cells.append(f'<label><input type="checkbox" style="outline:1px dashed var(--accent);outline-offset:1px" data-mixed>{lb} <span class="of">{st}</span></label>')
    return f'<span class="cell svelte-1wy4fr{NW(new)}" style="display:block"><div class="ticks"><span class="lb2">{label}</span>{"".join(cells)}</div></span>'


ICON = {
    'book': '<path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20"/>',
    'scan': '<path d="M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2M7 12h10"/>',
    'trash': '<path d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>',
    'users': '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75"/>',
    'minus': '<circle cx="12" cy="12" r="9"/><path d="M8 12h8"/>',
    'eye': '<path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/>',
    'cross': '<circle cx="12" cy="12" r="9"/><path d="M12 3v4M12 17v4M3 12h4M17 12h4"/>',
    'scissors': '<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M20 4 8.12 15.88M14.47 14.48 20 20M8.12 8.12 12 12"/>',
}


def tool(icon, label, new=False, title='', dim=False):
    t = f' title="{title}"' if title else ''
    return f'<button class="tool svelte-r6mtbs{NW(new)}{" dim" if dim else ""}"{t}><span class="ico svelte-r6mtbs"><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{ICON[icon]}</svg></span> <span class="svelte-r6mtbs">{label}</span></button>'


def what(name, a, b): return sec(name, f'<div class="wht"><b>{a}</b><span>{b}</span></div>')


nav_l, tl = parts('today-leg')
undo_done = tl['Mark']  # the leg tab's Undo / Redo / Done


def actions(*tools, scope='notebook'):
    """Actions: the tools, then the captured Undo / Redo / Done, its history renamed to the subject's."""
    ud = re.search(r'(<div class="btns svelte-ff9fzr">.*?Done</span></button><!----></div>)', undo_done, re.S).group(1)
    assert ud.count('<div') == ud.count('</div>'), 'unbalanced Undo/Done cut'
    names = {'notebook': 'notebook', 'scans': 'scans'}
    ud = ud.replace('survey edits', f'{names[scope]} edits')
    return sec('Actions', f'<div class="btns svelte-ff9fzr" style="display:flex;align-items:center">{"".join(tools)}</div>{ud}')


TRIPS = ['Lower Pitfall', 'Upper series', 'Survey 13']
TRIPN = ['Nov 29 · Lower Pitfall', 'Dec 6 · Upper series', 'Oct 18 · Survey 13']
STATIONS = ['Not set', 'B1', 'B12', 'B23', 'A7', 'C4']
ROLES = ['Instruments', 'Book', 'Sketch', 'Point', 'Photographer']
DECL_WARN = 'Changing it turns every bearing of this trip by the difference (46 shots). The compass cells keep what was read. Undo turns them back.'

# 1. one trip
f1 = ribbon(header(tab(nav_l, 'Trip'), [
    what('Trip', 'Lower Pitfall', 'Trip 3 of 12 · 46 shots · 612.4 ft'),
    sec('Name', grid(1, c_text('Name', 'Lower Pitfall', new=True, w=96))),
    sec('Trip', grid(2, c_date('Date', '2026-11-29', new=True), c_text('Instruments', 'DistoX2 #3', new=True, w=84), c_angle('Decl.', '+4.0', new=True, warn=DECL_WARN))),
    sec('Team', c_team([('Ana Ruiz', 'Instruments', ''), ('Ben Cole', 'Book', ''), ('Cat Diaz', 'Sketch', ''), ('Dev Patel', '', '')])),
    sec('Start', grid(1, c_text('Prefix', 'B', new=True, w=48), c_select('Start station', 'B12', STATIONS, new=True, w=74))),
    sec('Info', grid(3, c_info('Unit', 'feet'), c_info('Tape', 'slope'), c_info('Decl. from', 'typed'), c_info('Order', '3 of 12'), c_info('Shots', '46'), c_info('Length', '612.4 ft'))),
    actions(tool('book', 'Open page', new=True, title='Turn the Notebook to this trip'), tool('scan', 'Scans', new=True, title="Show this trip's pages in the Scans panel"), tool('trash', 'Delete trip', new=True, title='Delete this trip, its shots and what is drawn on them (Undo brings it back)')),
]),
    'One trip: Lower Pitfall (picked from the Notebook header’s trip chip)',
    '<ul><li><b>Name</b> (piece 2\'s Name group): only when ONE trip is picked. Empty is allowed and reads “Untitled trip”, as in the Notebook.</li>'
    '<li><b>Trip</b> group: <b>Date</b> (a date field; the engine\'s rule, 2025-03-02, is kept), <b>Instruments</b>, <b>Decl.</b> The ⚠ says what a declination change does (rest on it): every bearing of the trip turns by the difference. After a change the ribbon\'s message line reads “Turned 46 bearings by +1.5°. Undo turns them back.”</li>'
    '<li><b>Team</b>: today\'s team chips (TeamField), now a registry setting. Clicking a chip picks that member (next tab but one); × takes the caver off; typing suggests cavers as today.</li>'
    '<li><b>Start</b>: <b>Prefix</b> and <b>Start station</b>, one trip only. A prefix another trip uses is allowed with a warning (see the decisions).</li>'
    '<li><b>Info</b> (read-only): unit, tape mode, where the declination came from, order among the trips, shot count, length.</li>'
    '<li>Undo here is the Notebook\'s history (the header already writes there).</li></ul>')

# 2. three trips
f2 = ribbon(header(tab(nav_l, 'Trips (3)'), [
    what('Trips', '3 trips', 'Shift-click adds · Esc clears'),
    sec('Trip', grid(2, c_date('Date', '', new=True, various=True), c_text('Instruments', 'DistoX2 #3', new=True, w=84), c_angle('Decl.', '', new=True, various=True, warn='Typing one value sets it on all three trips; each trip turns its own bearings by its own difference (132 shots in all). One undo step.'))),
    sec('Team', c_team([('Ana Ruiz', 'various', ''), ('Ben Cole', '', '2 of 3'), ('Cat Diaz', '', '1 of 3')], add='Add to all')),
    sec('Info', grid(3, c_info('Unit', 'feet'), c_info('Tape', 'slope'), c_info('Decl. from', 'VARIOUS'), c_info('Shots', '132 in all'), c_info('Length', '1 842 ft in all'))),
    actions(tool('scan', 'Scans', new=True, title="Show these trips' pages in the Scans panel")),
]),
    'Three trips picked (Shift-click in the Notebook\'s trip list): Lower Pitfall, Upper series, Survey 13',
    '<ul><li>No <b>Name</b>, <b>Start</b> or <b>Order</b>: those are for one trip. No Open page or Delete trip either.</li>'
    '<li><b>Date</b> and <b>Decl.</b> differ, so they read VARIOUS; typing one sets it on all three (one undo step). Instruments are the same on all three, so it shows.</li>'
    '<li><b>Team</b>: a caver on every picked trip is a plain chip (× takes them off all three). One on only some is dashed and says how many; <b>+</b> adds them to the rest. Typing a name adds that caver to all three. Ana\'s role differs between the trips, so it reads “various”.</li>'
    '<li><b>Shots</b> and <b>Length</b> are totals; the other Info rows show what the trips share, or VARIOUS.</li></ul>')

# 3. one member
f3 = ribbon(header(tab(nav_l, 'Team member'), [
    what('Member', 'Ana Ruiz', 'on Lower Pitfall · Nov 29'),
    sec('Team', grid(1, c_text('Role', 'Instruments', new=True, w=120, extra=''), c_info('Caver', 'Ana Ruiz'))),
    sec('Info', grid(1, c_info('Trips', '7 in this cave'), c_info('Other roles', 'book, point'))),
    actions(tool('users', 'Cavers', new=True, title='Show Ana Ruiz in the Cavers list (rename, note, merge)'), tool('minus', 'Take off trip', new=True, title='Take Ana Ruiz off Lower Pitfall (Undo puts her back)')),
]),
    'One trip member: Ana Ruiz on Lower Pitfall (picked by clicking her chip)',
    '<ul><li><b>Role</b> (new place): a text field with the five roles offered as you type (Instruments, Book, Sketch, Point, Photographer); anything else can be typed (“photo” is kept as Photographer, as today). Empty clears it.</li>'
    '<li>Several members picked (Shift-click chips): one Role for all of them, VARIOUS when they differ.</li>'
    '<li>Her name, note and merging are the <b>caver</b>\'s settings (Cavers panel, already on the registry): <b>Cavers</b> opens her there.</li></ul>')

# 4. two scan pages
f4 = ribbon(header(tab(nav_l, 'Scan pages (2)'), [
    what('Pages', '2 pages', 'Nov 29 / p3.jpg, p4.jpg'),
    sec('Note', grid(1, c_text('Note', '', various=True, w=110))),
    sec('Page', grid(1, c_check('Complete', new=True, mixed=True, quiet=True), c_check('Hidden', new=True))),
    sec('Trip', c_ticks('Trips', [('Lower Pitfall', True), ('Upper series', '1 of 2'), ('Survey 13', False)])),
    sec('Fit', grid(1, c_seg('Fit', ['Rigid', 'Warp', 'Rubber'], 'Warp', new=True))),
    sec('Scan', grid(1, c_check('Clean paper', on=True), c_range('Strength', 0.5, '50%'), c_range('Opacity', 0.6, '', various=True))),
    actions(tool('cross', 'Align under map', title='One page at a time', dim=True), tool('scissors', 'Trim to outline', title='One page at a time', dim=True), scope='scans'),
]),
    'Two scan pages picked in the Scans list (Shift-click): p3.jpg (complete) and p4.jpg (not yet)',
    '<ul><li><b>Page</b> (new group): <b>Complete</b> (differs, so its box is dashed; a click marks both) and <b>Hidden</b> (hides both from CaveCAD; nothing is deleted; they stay picked and come back from the Hidden list). One engine call for all the picked pages, one undo step.</li>'
    '<li><b>Trips</b> (new): which trips the pages go with. p3 is linked to Upper series too, so that box is dashed (1 of 2). Ticking links both; unticking takes them off, which drops that trip\'s matches and outlines for them (the message says so; Undo brings them back).</li>'
    '<li><b>Fit</b> (new group: Rigid / Warp / Rubber, today only inside Align under map) and <b>Scan</b> (the look settings already on the registry). Both belong to a page <i>as placed</i> in a view for a trip: here the Map under Lower Pitfall, the trip open in the Notebook (see the decisions).</li>'
    '<li><b>Note</b>: the page\'s team note (already a registry setting for placed scans). No <b>Info</b>: where a page is placed, its matches and drift are read for one page at a time (see the phone).</li>'
    '<li><b>Align under map</b> and <b>Trim to outline</b> stay actions, for one page at a time (greyed here).</li></ul>')

# ---- where things are picked (small drawings of the Notebook header and the Scans list) ----
where = '''<div class="where">
<div class="pane"><h4>Notebook header (desktop)</h4><div class="nbh">
  <span class="tripchip nw" title="Click: pick this trip (its tab opens in the ribbon). Shift-click another trip in the list to add it.">3. Lower Pitfall ▾</span>
  <label>Name <input value="Lower Pitfall" style="width:110px"></label><label>Date <input value="2026-11-29" style="width:84px"></label>
  <span>Team <span class="tchip">Ana Ruiz<span class="role"> · Instruments</span></span> <span class="tchip">Ben Cole<span class="role"> · Book</span></span></span>
  <label>Decl. <input value="4.0" style="width:36px">°</label></div>
  <div class="trlist"><div><span>1. Survey 13</span><span>Oct 18</span></div><div class="on"><span>2. Upper series</span><span>Dec 6</span></div><div class="on"><span>3. Lower Pitfall</span><span>Nov 29</span></div><div><span>4. Stream crawl</span><span>Dec 13</span></div>
  <p>Click turns the page and picks the trip · Shift-click picks several · Ctrl/⌘-click adds or drops one</p></div>
  <p class="foldnote" style="max-width:520px">The trip chooser becomes a chip that opens this list. The header's own fields stay (notes are typed here) and write through the same registry settings as the ribbon. Clicking a team chip picks that member.</p>
</div>
<div class="pane"><h4>Scans list (desktop and phone)</h4><div class="sctree">
  <div class="f">▾ Nov 29 &nbsp;<span class="ro">1/4</span></div>
  <div style="padding-left:20px" class="done">p1.jpg<span class="ok">✓</span></div><div style="padding-left:20px">p2.jpg</div>
  <div style="padding-left:20px" class="on done">p3.jpg<span class="ok">✓</span></div><div style="padding-left:20px" class="on">p4.jpg</div>
  <div class="f">▸ Dec 6 &nbsp;<span class="ro">0/3</span></div></div>
  <p class="foldnote" style="max-width:290px">Click shows the page and picks it; Shift-click picks a run, Ctrl/⌘-click adds or drops one. The folder menu's Mark all complete runs the same Complete setting on every page in it.</p>
</div></div>'''

# ---- phones ----
def prow(lb, inner, new=False): return f'<div class="row"><span class="lb"><span class="marklbl{" nw lbdot" if new else ""}">{lb}</span></span>{inner}</div>'
def psel(v, o=()): return '<select>' + (f'<option selected>{v}</option>' if v not in o else '') + ''.join(f'<option{" selected" if x == v else ""}>{x}</option>' for x in o) + '</select>'
def pchk(lb, on=False, new=False): return f'<label class="row pchk"><input type="checkbox"{" checked" if on else ""}><span class="marklbl{" nw lbdot" if new else ""}">{lb}</span></label>'
def pro(lb, v): return prow(lb, f'<span class="ro">{v}</span>', True)


appbar = '<div class="appbar"><span class="pill on">Survey</span><span class="pill">Sketch</span><span class="pill">Map</span><span class="pill">Cave</span></div>'
survey_bg = '''<svg viewBox="0 0 360 230" preserveAspectRatio="xMidYMid slice"><rect width="360" height="230" fill="var(--bg)"/>
<rect x="8" y="8" width="344" height="34" rx="8" fill="var(--panel-2)" stroke="var(--accent)"/><text x="20" y="30" font-size="14" fill="#fff" font-weight="600">3. Lower Pitfall ▾</text><text x="250" y="30" font-size="12" fill="#a9b8c6">More</text>
''' + ''.join(f'<text x="14" y="{66 + i * 26}" font-size="13" fill="#a9b8c6">{r}</text>' for i, r in enumerate(['B12 → B13 · 18.4 ft · 312.5° · −6.0°', 'B13 → B14 · 9.1 ft · 288.0° · +2.5°', 'B14 → B15 · 22.7 ft · 301.0° · −11.0°', 'B15 → B16 · 12.0 ft · 296.5° · 0.0°', 'B16 → B17 · 7.3 ft · 270.0° · +4.0°', 'B17 → B18 · 15.9 ft · 255.5° · −3.0°'])) + '</svg>'
phone_trip = f'''<div class="phn tall"><div class="status">9:41</div>{appbar}<div class="canvas">{survey_bg}
<div class="strip"><header><strong>Trip</strong><span class="what">Lower Pitfall · 46 shots · 612.4 ft</span><button class="done">Done</button></header><div class="body">
<div class="gh">Name</div>{prow('Name', '<input value="Lower Pitfall">', True)}
<div class="gh">Trip</div>{prow('Date', '<input type="date" value="2026-11-29" style="color-scheme:dark">', True)}{prow('Instr.', '<input value="DistoX2 #3">', True)}{prow('Decl.', '<input class="n" value="+4.0"><span class="unit">°</span>', True)}
<p class="hint2">Changing it turns every bearing of this trip (46 shots). Undo turns them back.</p>
<div class="gh">Team</div><div class="chips"><span class="tchip">Ana Ruiz<span class="role"> · Instr.</span><button class="x">×</button></span><span class="tchip">Ben Cole<span class="role"> · Book</span><button class="x">×</button></span><span class="tchip">Cat Diaz<span class="role"> · Sketch</span><button class="x">×</button></span><span class="tchip">Dev Patel<button class="x">×</button></span><input class="tadd" placeholder="Add caver…"></div>
<div class="gh">Start</div>{prow('Prefix', '<input class="n" value="C" style="text-align:left">', True)}<p class="warn2">Upper series already uses C. <button class="pbtn" style="min-height:28px;padding:0 8px">Use D</button></p>{prow('Start', psel('B12', STATIONS), True)}
<div class="gh">Info</div>{pro('Unit', 'feet')}{pro('Tape', 'slope')}{pro('Decl. from', 'typed')}{pro('Order', '3 of 12')}{pro('Shots', '46')}{pro('Length', '612.4 ft')}
<div class="btnrow" style="margin-top:4px"><button class="pbtn">Scans</button><button class="pbtn">Undo</button></div>
</div></div></div></div>'''

scans_bg = '''<svg viewBox="0 0 360 230" preserveAspectRatio="xMidYMid slice"><rect width="360" height="230" fill="var(--bg)"/>
<rect x="40" y="14" width="280" height="200" rx="3" fill="#e9e3d3" transform="rotate(-2 180 114)"/>
<path d="M70 70 L150 60 L220 95 L290 88" stroke="#3a4a5a" stroke-width="2" fill="none" transform="rotate(-2 180 114)"/>
<path d="M70 52 C110 40,160 44,220 74 S280 70,300 68 M70 92 C110 82,160 84,215 118 S280 110,300 108" stroke="#6a7a8a" stroke-width="1.2" fill="none" transform="rotate(-2 180 114)"/>
<text x="60" y="190" font-size="12" fill="#5a6a7a" transform="rotate(-2 180 114)">B12  18.4  312.5  -6</text></svg>'''
phone_scan = f'''<div class="phn tall"><div class="status">9:41</div><div class="appbar"><span class="pill">Survey</span><span class="pill">Sketch</span><span class="pill on">Scans</span><span class="pill">Cave</span></div><div class="canvas">{scans_bg}
<div class="strip"><header><strong>Scan page</strong><span class="what">Nov 29 / p4.jpg · Map · 4 matches</span><button class="done">Done</button></header><div class="body">
<div class="gh">Note</div><textarea placeholder="Note">Second half of the stream crawl; LRUDs on the back</textarea>
<div class="gh">Page</div>{pchk('Complete', new=True)}{pchk('Hidden', new=True)}
<div class="gh">Trip</div>{pchk('Lower Pitfall', on=True, new=True)}{pchk('Upper series', new=True)}{pchk('Survey 13', new=True)}
<div class="gh">Fit</div>{prow('Fit', '<span class="seg3"><button class="pbtn">Rigid</button><button class="pbtn" aria-pressed="true">Warp</button><button class="pbtn">Rubber</button></span>', True)}<div class="gh">Scan</div>{pchk('Clean paper', on=True)}{prow('Strength', '<input type="range" min="0" max="1" step="0.05" value="0.5"><span class="unit">50%</span>')}{prow('Opacity', '<input type="range" min="0" max="1" step="0.05" value="0.6"><span class="unit">60%</span>')}
<div class="gh">Info</div>{pro('Placed', 'Map · Lower Pitfall')}{pro('Matches', '4')}{pro('Drift', '0.3 ft')}
<div class="btnrow" style="margin-top:4px"><button class="pbtn">Align</button><button class="pbtn">Trim</button><button class="pbtn">Undo</button></div>
</div></div></div></div>'''

media = open(f'{D}/media-registry-mockup.html').read().split('\n')
start = next(i for i, l in enumerate(media) if 'phones ----' in l)
end = next(i for i, l in enumerate(media) if '.phn .sel-ring' in l)
phone_css = '\n'.join(media[start:end + 1])

GIVEN, CLAUDE = '<span class="by n">given</span>', '<span class="by">decided by Claude, for review</span>'
DECIDED = [
    ('Three new kinds of picked thing', 'Registry subject kinds <code>trip</code>, <code>member</code> and <code>scanpage</code>. A trip is picked from the Notebook header, the Trip sheet or the new trip chip in the Survey / Notebook panel; several with Shift-click in a trip list. A member by clicking a team chip. A scan page from the Scans list (several allowed). Each gets the standard picked-things tab (What, registry groups, Actions) and the phone strip.', GIVEN),
    ('Trip settings', 'Name; Date (several: the same date for all); Team (add / remove cavers; several: add to all, remove from all); Instruments; Declination (turns every bearing, so the field warns; several: the same value); Station prefix and Start station (one trip only). Read-only: distance unit, tape mode, declination source, order, shot count, length. The start station\'s LRUD and start note stay on the station.', GIVEN),
    ('Member', 'Role: the five roles or a typed one; several members: the same role.', GIVEN),
    ('Scan page', 'Fit mode (rigid / warp / rubber), Complete, Hidden, Trips it is linked to, the existing look (clean, strength, opacity) and Note. Matches and the outline stay actions (Align, Trim).', GIVEN),
    ('Retire only what the registry draws the same', 'Otherwise the panel keeps its UI and calls the same registry property, so a panel edit and a ribbon edit are one code path.', GIVEN),
    ('Ids', 'A trip subject\'s id is the trip id. A member\'s is <code>&lt;trip&gt;\\t&lt;caver&gt;</code> (not the member record\'s id: a team that is only written on an older trip has no member records until its first change, and <code>cave_team::set_role</code> makes them then). A scan page\'s is its path without the piece mark (a second sketch on a page is the same page). A placed scan stays the <code>scan</code> subject (trip, view, path).', CLAUDE),
    ('These kinds are picked on their own', 'Picking a trip, member or scan page lets go of other kinds, and Shift-click adds only the same kind. A mix would share nothing: trips and members have no Note.', CLAUDE),
    ('Where trips are picked', 'Desktop: the Notebook\'s trip chooser becomes a chip that opens a trip list (click turns the page and picks the trip; Shift-click picks a run; Ctrl/⌘-click adds or drops one). The Notebook\'s Trip settings button now picks the trip (its tab) instead of opening the sheet. The Cave Shelf\'s trip table, for the open cave, picks the same way. Phone: tapping the trip name in the Survey header picks it and shows the strip; Survey › More › Edit trip does the same. The phone picks one trip at a time (no several-trip pick on the phone in this piece).', CLAUDE),
    ('Groups', '<code>GROUPS</code> gains <b>Team</b>, <b>Start</b>, <b>Page</b> and <b>Fit</b>. Trip Name uses piece 2\'s <b>Name</b> (one-only); Date, Instruments and Decl. go in the existing <b>Trip</b>; the team chips and a member\'s Role in <b>Team</b>; Prefix and Start station in <b>Start</b>; Complete and Hidden in <b>Page</b>; a page\'s Trips in <b>Trip</b>; Fit mode in <b>Fit</b>, its own group before <b>Scan</b> (so at 1440 px two pages fold only Actions, never the look); read-only rows in <b>Info</b>. Order (with piece 2): Name, Clip, Note, Symbol, Line, Text format, Leader, Dimensions, Measured, Flags, Mark, Lead, Trip, Team, Start, Page, Fit, Scan, Photo, Voice note, Aim, By, Caver, Info. At 1440 px one trip folds Info and Actions (Name, Trip, Team and Start stay open).', CLAUDE),
    ('One-trip settings', 'Name, Prefix, Start station and Order use piece 2\'s <code>one: true</code>. Name is one-only because three trips with one name is never wanted (the name tells the pages apart). Empty is allowed (“Untitled trip”), as in the Notebook.', CLAUDE),
    ('Date', 'A new <code>date</code> control (a date field; empty clears; the engine\'s <code>is_date</code> rule). Several trips: one date for all, not a relative shift (a trip is a day). A trip with no date keeps the Notebook\'s amber “no date” hint.', CLAUDE),
    ('Declination', 'An angle field written with <code>notebook_set_declination</code> (±90°, the engine\'s rule). No confirm box: the field\'s ⚠ and tooltip say it turns every bearing, the message after the change says how many it turned, and Undo turns them back. Several trips: one value for all, each trip turning by its own difference, one undo step. The engine also marks the trip\'s declination source as typed (today it leaves “file” or “IGRF”, which Info would then show wrongly).', CLAUDE),
    ('Team as a setting', 'A new <code>team</code> control: the Prop gets <code>team: { list, add, remove }</code> and RegistryGroup / CommonProps draw <code>TeamField</code>, which takes a list of trips. One trip: today\'s chips exactly. Several: every caver on any of them; one on only some is dashed with “2 of 3” and a + that adds them to the rest; × takes a caver off every picked trip; typing adds to all. One undo step each.', CLAUDE),
    ('Role\'s home', 'On the desktop, clicking a team chip picks the member and the ribbon shows Role; the chip\'s role pop-up is retired from the Notebook header (the registry draws the same). The Trip sheet (phone, and New trip) keeps its pop-up, writing through the <code>member.role</code> property.', CLAUDE),
    ('Role field', 'A <code>text</code> control with <code>options</code> (new: a text setting with options offers them as you type, a datalist), so the five roles are offered and anything else can be typed; <code>canonical_role</code> keeps “photo” as Photographer. Empty clears. Several members, on one trip or several: one role for all.', CLAUDE),
    ('Prefix: warned, not refused', 'The task said “unique”. Today the engine and the Trip sheet allow a prefix another trip uses, with a warning, because a team may carry on another team\'s line on purpose. That stays: a clash shows the sheet\'s warning naming the other trip, with “Use D” (the next free letter). The prefix rule (letters and digits, up to 8, not ending in a digit) is still enforced.', CLAUDE),
    ('Start station', 'A choice of the cave\'s stations and “Not set”, one trip only. When the trip is open in the in-cave Survey, the Survey takes it up at once (<code>syncToTrip</code>, as the sheet does).', CLAUDE),
    ('Trip Info', 'Unit (feet / metres), Tape (slope / horizontal), Decl. from (file / typed / IGRF / —), Order (“3 of 12”, one trip only), Shots, Length (View tab\'s unit). Several trips: Shots and Length are totals (“132 in all”); the others show the shared value or VARIOUS. An info Prop gets <code>total?(subjects)</code> for that.', CLAUDE),
    ('Histories', 'Trip and member edits are undone in the Notebook\'s history (<code>notebook</code>: the header already writes there); scan pages in <code>scans</code>. CommonProps\' list of histories gains <code>trip</code>/<code>member</code> → notebook and <code>scanpage</code> → scans.', CLAUDE),
    ('Notebook header and Trip sheet stay', 'They are where a page is typed and a trip is started, so their fields stay, but they write through the registry properties (one code path). On the phone, Edit trip opens the strip; the Trip sheet stays for New trip (its “agree letters” advice).', CLAUDE),
    ('Picking scan pages', 'Clicking a page in the Scans list shows it and picks it; Shift-click picks a run, Ctrl/⌘-click adds or drops one; phone: a tap picks one. Folders still fold; the folder menu\'s Mark all complete / incomplete and Hide run the same properties on every page in the folder.', CLAUDE),
    ('Fit and look belong to a placement', 'They are kept per trip, view and page. A scan page uses ONE placement: the Scans panel\'s view (Map / Profile / Section) for the trip open in the Notebook if the page is linked to it, else its only linked trip. With none (not linked, or linked to several and none open) the Fit and look rows do not show and Info says “Not placed”. The same properties (<code>scan.fit</code>, <code>scan.clean</code> ...) apply to the placed scan (<code>scan</code>), so a scan picked under the Map gets Fit too.', CLAUDE),
    ('Fit', 'Segmented Rigid / Warp / Rubber; it applies only to a placement that has matches (the engine ignores it otherwise). Warp with fewer than three matches is fitted rigid by the engine: a hint says so.', CLAUDE),
    ('Trips of a page', 'A new <code>multi</code> control: one tick box per trip, dashed with “1 of 2” when the picked pages differ. Ticking links every picked page; unticking unlinks, which drops that trip\'s matches and outlines for those pages in every view (engine <code>unlink</code>). No confirm box (the Unlink button today has none): the message says what went, Undo brings it back.', CLAUDE),
    ('Complete and Hidden', 'Toggles written in ONE engine call for all picked pages (<code>scan_set_complete</code> / <code>scan_set_hidden</code> take lists): a Prop may give <code>writeMany(subjects, v)</code>, which <code>writeAll</code> uses when present. A hidden page stays picked (its What says “hidden”) and leaves the list as today; the Hidden list shows it again.', CLAUDE),
    ('Scan page Info', 'Placed (the view and trip of the placement used), Matches (count) and Drift (how far the survey has bent under it, from <code>scan_alignment</code>), for ONE page only (<code>one: true</code>): with several they would only read VARIOUS.', CLAUDE),
    ('Note', 'The page\'s team note, the property placed scans already use (<code>note-prop</code>, by path).', CLAUDE),
    ('ScanTab retires', 'Placed scans join the registry tab (<code>BY_REGISTRY</code> gains <code>scan</code>): it draws the same three settings plus Fit and Note, so <code>components/ScanTab.svelte</code> and its <code>INSPECTORS</code> entry go.', CLAUDE),
    ('Actions', 'Trip: Open page, Scans, Delete trip (one trip; the Notebook\'s own, with its counts). Member: Cavers (shows the caver in the Cavers list), Take off trip. Scan page: Align under map and Trim to outline (one linked page). Each tab ends with its history\'s Undo / Redo and Done.', CLAUDE),
    ('Engine: no new fields', 'Every setting uses a field that exists (<code>TripName</code>, <code>TripDate</code>, <code>TripInstruments</code>, <code>TripDeclination</code>, <code>TripPrefix</code>, <code>TripStartStation</code>, <code>MemberRole</code>, <code>TripScans</code>, <code>TripScanAlign</code>, <code>ScanComplete</code>, <code>ScanNote</code>, the <code>scan-hidden:</code> setting). No format change, no museum folder.', CLAUDE),
]
dec_html = '<ol class="q">' + ''.join(f'<li><b>{t}.</b> {b}{w}</li>' for t, b, w in DECIDED) + '</ol>'

RESOLVED = [
    ('Is a trip\'s fit mode a page setting?', 'No: fit mode and look are kept per trip, view and page (<code>TripScanAlign</code>, <code>cave_scans::look</code>), so a page uses one placement (decision 22).'),
    ('Does a typed declination say where it came from?', 'Not today: <code>set_trip_declination</code> never writes <code>TripDeclinationSource</code>, only import does. Fixed in the engine part (decision 12).'),
    ('Does unlinking a page lose work?', 'Yes: <code>cave_scans::unlink</code> drops that trip\'s placements and outlines for the page. Undo brings them back; the message says so (decision 24).'),
    ('Can a member be picked before the team has member records?', 'Yes, by trip and caver (decision 6); <code>set_role</code> makes the records first (<code>import_team</code>).'),
    ('Is there a reader for one trip?', 'Only the whole notebook page (<code>notebook_page</code>, every row). A small <code>trip_detail</code> door is added for the registry.'),
    ('Must the prefix be unique?', 'The engine warns, it does not refuse; kept (decision 16), for review.'),
]
res_html = '<ol class="q">' + ''.join(f'<li><b>{q}</b> {a}</li>' for q, a in RESOLVED) + '</ol>'

page = open(sys.argv[2]).read()
page = page.replace('/*PHONECSS*/', phone_css)
page = page.replace('<!--WHERE-->', where)
page = page.replace('<!--DESK-->', f1 + f2 + f3 + f4)
page = page.replace('<!--PHONES-->', f'<div class="phones"><div class="pcol"><p class="why">One trip picked on the phone (tap the trip name in the Survey header, or More › Edit trip): the whole strip, drawn tall to show every row (it scrolls in the app). The prefix typed clashes, so the warning shows.</p>{phone_trip}</div><div class="pcol"><p class="why">One scan page picked in the Scans list: the whole strip, drawn tall the same way.</p>{phone_scan}</div></div>')
page = page.replace('<!--DECIDED-->', dec_html)
page = page.replace('<!--RESOLVED-->', res_html)
assert '<!--' + 'DESK-->' not in page
open(f'{D}/registry-trips-scans-mockup.html', 'w').write(page)
print('ok', len(page))
